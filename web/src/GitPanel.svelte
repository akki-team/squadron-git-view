<script lang="ts">
  import { parsePatch } from 'diff'
  import { ask, call, errorText, message, onRefresh, t, tag } from './bridge'
  import DiffView from './DiffView.svelte'
  import type { Changes, Hunk } from './diff'
  import { ancestors, layout, owners, type Branch, type Commit, type Graph } from './gitgraph'

  const ROW = 28
  const LANE = 12
// shortcut: lanes past this are clipped so subjects stay readable, make the column resizable if that hides too much
const MAX_LANES = 10
  const WIP = 'WIP'
  const PALETTE = ['#9ad6cb', '#8fb3d9', '#b8d98c', '#d7a6e0', '#f0c674', '#7fd1e8', '#f59e8c', '#c9b2ff']

  let graph = $state<Graph | null>(null)
  let wip = $state<Changes | null>(null)
  let error = $state('')
  let filter = $state('')
  let search = $state('')
  let onlyHead = $state(false)
  let focus = $state('')
  let tagsOpen = $state(false)
  let selected = $state('')
  let files = $state<Changes | null>(null)
  let file = $state('')
  let whole = $state(false)
  let patch = $state<{ hunks: Hunk[]; binary: boolean } | null>(null)
  let busy = $state(false)
  let rowsEl = $state<HTMLElement>()

  let loads = 0
  async function load() {
    const run = ++loads
    try {
      const [found, changes] = await Promise.all([
        call<Graph>('graph'),
        call<Changes>('changes').catch(() => null),
      ])
      if (run !== loads) return
      graph = found
      wip = changes
      error = ''
      const gone = selected === WIP ? !changes?.files.length : !found.commits.some((c) => c.hash === selected)
      if (!selected || gone) select(changes?.files.length ? WIP : found.hash)
    } catch (e) {
      if (run === loads) error = errorText(e)
    }
  }

  load()
  onRefresh(load)

  const keyOf = (b: Branch) => (b.remote ? b.name.slice(b.name.indexOf('/') + 1) : b.name)
  const base = $derived((graph?.branches.find((b) => !b.remote && !b.upstream && b.against)?.against ?? 'main').replace(/^[^/]+\//, ''))
  const colors = $derived.by(() => {
    const map = new Map<string, string>([[base, 'var(--accent)']])
    for (const b of graph?.branches ?? []) if (!map.has(keyOf(b))) map.set(keyOf(b), PALETTE[(map.size - 1) % PALETTE.length])
    return map
  })
  const colorOfBranch = (b: Branch) => colors.get(keyOf(b)) ?? 'var(--text-faint)'
  const owner = $derived(graph ? owners(graph.commits, graph.branches, base) : new Map<string, string>())
  const colorOf = (c: Commit) => (c.hash === WIP ? 'var(--text-muted)' : (colors.get(owner.get(c.hash) ?? '') ?? 'var(--text-faint)'))

  const locals = $derived((graph?.branches ?? []).filter((b) => !b.remote && b.name.toLowerCase().includes(filter.toLowerCase())).sort((a, b) => Number(b.name === graph?.head) - Number(a.name === graph?.head)))
  const remotes = $derived((graph?.branches ?? []).filter((b) => b.remote && b.name.toLowerCase().includes(filter.toLowerCase())))
  const refs = $derived.by(() => {
    const map = new Map<string, Branch[]>()
    for (const b of graph?.branches ?? []) map.set(b.hash, [...(map.get(b.hash) ?? []), b])
    return map
  })
  const tags = $derived.by(() => {
    const map = new Map<string, string[]>()
    for (const tg of graph?.tags ?? []) map.set(tg.hash, [...(map.get(tg.hash) ?? []), tg.name])
    return map
  })

  const commits = $derived.by(() => {
    if (!graph) return []
    let list = graph.commits
    if (onlyHead && graph.hash) {
      const kept = ancestors(list, graph.hash)
      list = list.filter((c) => kept.has(c.hash))
    }
    if (!wip?.files.length || !graph.hash) return list
    return [{ hash: WIP, parents: [graph.hash], author: '', date: '', subject: '', body: '' }, ...list]
  })
  const lay = $derived(layout(commits))
  const width = $derived(Math.min(lay.lanes, MAX_LANES) * LANE + 10)
  const followed = $derived.by(() => {
    const b = graph?.branches.find((x) => x.name === focus)
    return b && graph ? ancestors(graph.commits, b.hash) : null
  })
  function dim(c: Commit) {
    if (c.hash === WIP) return !!followed && focus !== graph?.head
    if (followed && !followed.has(c.hash)) return true
    const q = search.trim().toLowerCase()
    return !!q && !c.subject.toLowerCase().includes(q) && !c.author.toLowerCase().includes(q) && !c.hash.startsWith(q)
  }

  const x = (lane: number) => 10 + lane * LANE
  const y = (row: number) => row * ROW + ROW / 2
  function path(e: { from: number; to: number; lane: number }) {
    const x1 = x(lay.col[e.from])
    const y1 = y(e.from)
    if (e.to < 0) return `M${x1},${y1} L${x1},${y1 + ROW / 2}`
    const xl = x(e.lane)
    const x2 = x(lay.col[e.to])
    const y2 = y(e.to)
    const bend = (ax: number, ay: number, bx: number, by: number) => (ax === bx ? ` L${bx},${by}` : ` C${ax},${ay + ROW / 2} ${bx},${by - ROW / 2} ${bx},${by}`)
    if (e.to - e.from === 1) return `M${x1},${y1}` + bend(x1, y1, x2, y2)
    return `M${x1},${y1}` + bend(x1, y1, xl, y(e.from + 1)) + ` L${xl},${y(e.to - 1)}` + bend(xl, y(e.to - 1), x2, y2)
  }
  function edgeColor(e: { from: number; to: number; lane: number; first: boolean }) {
    const child = commits[e.from]
    const parent = commits[e.to]
    if (!parent) return colorOf(child)
    if (!e.first || child.hash === WIP) return colorOf(parent)
    return lay.col[e.to] === e.lane ? colorOf(parent) : colorOf(child)
  }

  const relative = new Intl.RelativeTimeFormat(tag(), { numeric: 'auto' })
  function ago(iso: string) {
    const s = (new Date(iso).getTime() - Date.now()) / 1000
    for (const [unit, n] of [['year', 31536e3], ['month', 2592e3], ['week', 604800], ['day', 86400], ['hour', 3600], ['minute', 60]] as const)
      if (Math.abs(s) >= n) return relative.format(Math.round(s / n), unit)
    return relative.format(0, 'minute')
  }
  const short = (h: string) => h.slice(0, 7)
  const home = (p: string) => p.replace(/^\/home\/[^/]+|^\/Users\/[^/]+/, '~')

  let picks = 0
  function select(hash: string) {
    selected = hash
    file = ''
    patch = null
    files = null
    const run = ++picks
    if (hash === WIP) files = wip
    else if (hash)
      call<Changes>('commit', { hash })
        .then((found) => run === picks && (files = found))
        .catch((e) => run === picks && (error = errorText(e)))
  }

  let patches = 0
  function show(path: string) {
    file = path
    patch = null
    if (!files) return
    const run = ++patches
    call<string>('patch', { from: files.from, now: files.now, path })
      .then((text) => run === patches && (patch = { hunks: (parsePatch(text)[0]?.hunks ?? []) as Hunk[], binary: /^Binary files /m.test(text) }))
      .catch((e) => run === patches && (error = errorText(e)))
  }

  function reveal(hash: string) {
    const at = commits.findIndex((c) => c.hash === hash)
    if (!rowsEl || at < 0) return
    if (at * ROW < rowsEl.scrollTop || (at + 1) * ROW > rowsEl.scrollTop + rowsEl.clientHeight) rowsEl.scrollTop = at * ROW - rowsEl.clientHeight / 3
  }

  function keys(event: KeyboardEvent) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
    event.preventDefault()
    const at = commits.findIndex((c) => c.hash === selected)
    const next = commits[Math.max(0, Math.min(commits.length - 1, at + (event.key === 'ArrowDown' ? 1 : -1)))]
    if (next) {
      select(next.hash)
      reveal(next.hash)
    }
  }

  function follow(b: Branch) {
    focus = focus === b.name ? '' : b.name
    if (focus) {
      select(b.hash)
      reveal(b.hash)
    }
  }

  async function switchTo(b: Branch) {
    if (!graph || busy || (!b.remote && b.name === graph.head)) return
    let name = b.name
    if (b.remote) {
      name = keyOf(b)
      const local = graph.branches.find((x) => !x.remote && x.name === name)
      if (local) return switchTo(local)
    } else if (b.worktree) {
      await message(t('shell.gitElsewhereText', { name: b.name, path: home(b.worktree) }), { title: t('shell.gitElsewhereTitle') })
      return
    }
    const count = wip?.files.length ?? 0
    if (
      count &&
      !(await ask(t('shell.gitStashAsk', { count, name }), {
        title: t('shell.gitSwitchTitle', { name }),
        kind: 'warning',
        okLabel: t('shell.gitStashAndSwitch'),
        cancelLabel: t('common.cancel'),
      }))
    )
      return
    busy = true
    try {
      await call('switch', { branch: name, stash: count > 0 })
      selected = ''
      await load()
    } catch (e) {
      await message(errorText(e), { title: t('shell.gitSwitchFailed', { name }), kind: 'error' })
    } finally {
      busy = false
    }
  }

  const detail = $derived(graph?.commits.find((c) => c.hash === selected))
  const containing = $derived(detail && graph ? graph.branches.filter((b) => ancestors(graph!.commits, b.hash).has(detail.hash)) : [])
  const current = $derived(graph?.branches.find((b) => !b.remote && b.name === graph?.head))
</script>

{#snippet branchRow(b: Branch)}
  {@const here = !b.remote && b.name === graph?.head}
  <li class="branch" class:here class:followed={focus === b.name}>
    <button
      class="name"
      title={[b.name, b.against ? t('shell.gitSync', { ahead: b.ahead, behind: b.behind, against: b.against }) : '', b.worktree && !here ? t('shell.gitOpenElsewhere', { path: home(b.worktree) }) : '', here ? '' : t('shell.gitSwitchTo', { name: b.name })].filter(Boolean).join('\n')}
      aria-pressed={focus === b.name}
      onclick={() => follow(b)}
      ondblclick={() => switchTo(b)}
    >
      <span class="dot" style:background={colorOfBranch(b)}></span>
      <span class="label">{b.name}</span>
      {#if b.worktree && !here}<span class="elsewhere" aria-label={t('shell.gitOpenElsewhere', { path: home(b.worktree) })}>⧉</span>{/if}
      {#if b.against}<span class="sync">{b.ahead ? `↑${b.ahead}` : ''}{b.behind ? ` ↓${b.behind}` : ''}{!b.ahead && !b.behind ? '✓' : ''}</span>{/if}
    </button>
    {#if !here}
      <button class="switch" disabled={busy} aria-label={t('shell.gitSwitchTo', { name: b.name })} onclick={() => switchTo(b)}>{t('shell.gitSwitch')}</button>
    {/if}
  </li>
{/snippet}

<div class="git">
  <div class="cols">
  <nav class="side" aria-label={t('shell.gitView')}>
    <input class="filter" placeholder={t('shell.gitFilterBranches')} bind:value={filter} />
    <h3>{t('shell.gitWorkingCopy')}</h3>
    <ul>
      {#each wip?.files ?? [] as f (f.path)}
        <li>
          <button
            class="change"
            title={f.path}
            onclick={() => {
              if (selected !== WIP) select(WIP)
              show(f.path)
            }}><span class="st {f.status}">{f.status}</span><span class="fname">{f.path.split('/').pop()}</span></button
          >
        </li>
      {:else}
        <li class="none">{t('shell.gitNothingToCommit')}</li>
      {/each}
    </ul>
    <h3>{t('shell.gitLocal')}</h3>
    <ul>
      {#each locals as b (b.name)}{@render branchRow(b)}{/each}
    </ul>
    {#if remotes.length}
      <h3>{t('shell.gitRemote')}</h3>
      <ul>
        {#each remotes as b (b.name)}{@render branchRow(b)}{/each}
      </ul>
    {/if}
    {#if graph?.tags.length}
      <h3><button class="fold" aria-expanded={tagsOpen} onclick={() => (tagsOpen = !tagsOpen)}>{tagsOpen ? '▾' : '▸'} {t('shell.gitTags')} <span class="count">{graph.tags.length}</span></button></h3>
      {#if tagsOpen}
        <ul>
          {#each [...graph.tags].reverse() as tg (tg.name)}
            <li class="branch">
              <button
                class="name"
                onclick={() => {
                  select(tg.hash)
                  reveal(tg.hash)
                }}><span class="dot tagdot"></span><span class="label">{tg.name}</span></button
              >
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </nav>

  <section class="history">
    <div class="toolbar">
      <span class="head" title={current && current.against ? t('shell.gitSync', { ahead: current.ahead, behind: current.behind, against: current.against }) : undefined}>
        ⎇ {graph ? graph.head || t('shell.gitDetached') : ''}
        {#if current?.against}<span class="sync">↑{current.ahead} ↓{current.behind} {current.against}</span>{/if}
      </span>
      <input class="filter" placeholder={t('shell.gitSearch')} bind:value={search} />
      <div class="seg">
        <button class:on={!onlyHead} aria-pressed={!onlyHead} onclick={() => (onlyHead = false)}>{t('shell.gitAllBranches')}</button>
        <button class:on={onlyHead} aria-pressed={onlyHead} onclick={() => (onlyHead = true)}>{t('shell.gitCurrentBranch')}</button>
      </div>
      {#if focus}
        <button class="chip" onclick={() => (focus = '')}>{t('shell.gitStopFollowing', { name: focus })} ×</button>
      {/if}
      <button class="chip" title={t('shell.gitRefresh')} aria-label={t('shell.gitRefresh')} onclick={load}>↻</button>
    </div>
    {#if error}<p class="error">{error}</p>{/if}
    {#if !graph}
      <p class="empty">{t('shell.gitReading')}</p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="rows" bind:this={rowsEl} tabindex="0" onkeydown={keys} role="listbox" aria-label={t('shell.gitView')}>
        <svg class="graph" width={width} height={commits.length * ROW} aria-hidden="true">
          {#each lay.edges as e, i (i)}
            <path d={path(e)} fill="none" stroke-width="2" style:stroke={edgeColor(e)} stroke-dasharray={commits[e.from].hash === WIP ? '3 3' : undefined} opacity={dim(commits[e.from]) || (e.to >= 0 && dim(commits[e.to])) ? 0.2 : 1} />
          {/each}
          {#each commits as c, i (c.hash)}
            {@const head = c.hash === graph.hash}
            <circle
              cx={x(lay.col[i])}
              cy={y(i)}
              r={head ? 6 : c.parents.length > 1 ? 4.5 : 4}
              stroke-width="2"
              style:stroke={head ? 'var(--text-strong)' : colorOf(c)}
              style:fill={c.hash === WIP ? 'var(--bg-main)' : c.parents.length > 1 ? 'var(--bg-main)' : colorOf(c)}
              stroke-dasharray={c.hash === WIP ? '2 2' : undefined}
              opacity={dim(c) ? 0.25 : 1}
            />
          {/each}
        </svg>
        {#each commits as c (c.hash)}
          <button class="row" class:selected={c.hash === selected} class:dim={dim(c)} class:wip={c.hash === WIP} style:padding-left="{width}px" role="option" aria-selected={c.hash === selected} onclick={() => select(c.hash)}>
            {#if c.hash === WIP}
              <span class="subject">{t('shell.gitUncommitted', { count: wip?.files.length ?? 0 })}</span>
            {:else}
              <span class="subject" title={c.subject}>
                {#each refs.get(c.hash) ?? [] as b (b.name)}
                  <span class="ref" title={b.name} class:remote={b.remote} class:here={!b.remote && b.name === graph.head} style:--ref={colorOfBranch(b)}>{b.name}</span>
                {/each}
                {#each tags.get(c.hash) ?? [] as name (name)}<span class="ref tagref" title={name}>{name}</span>{/each}
                {c.subject}
              </span>
              <span class="who">{c.author}</span>
              <span class="when" title={c.date}>{ago(c.date)}</span>
              <span class="hash">{short(c.hash)}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  </section>

  <section class="detail">
    {#if !selected}
      <p class="empty">{t('shell.gitPickCommit')}</p>
    {:else}
      <header>
        {#if selected === WIP}
          <h2>{t('shell.gitUncommittedOn', { name: graph?.head || t('shell.gitDetached') })}</h2>
        {:else if detail}
          <h2>{detail.subject}</h2>
          {#if detail.body}<p class="body">{detail.body}</p>{/if}
          <div class="meta">
            <span>{detail.author}</span>
            <span title={detail.date}>{ago(detail.date)}</span>
            <button class="link" title={t('shell.gitCopyHash')} onclick={() => navigator.clipboard.writeText(detail.hash)}>{short(detail.hash)}</button>
            {#if detail.parents.length}
              <span
                >{t('shell.gitParents')}
                {#each detail.parents as p (p)}<button
                    class="link"
                    onclick={() => {
                      select(p)
                      reveal(p)
                    }}>{short(p)}</button
                  >{/each}</span
              >
            {/if}
          </div>
          {#if containing.length}
            <div class="meta">
              {t('shell.gitContainedIn')}
              {#each containing.slice(0, 8) as b (b.name)}<span style:color={colorOfBranch(b)}>{b.name}</span>{/each}{containing.length > 8 ? '…' : ''}
            </div>
          {/if}
        {/if}
      </header>
      {#if files}
        <ul class="files">
          <li class="sum">
            {t('shell.gitFilesCount', { count: files.files.length })}
            <span class="add">+{files.files.reduce((n, f) => n + (f.add ?? 0), 0)}</span>
            <span class="del">−{files.files.reduce((n, f) => n + (f.del ?? 0), 0)}</span>
          </li>
          {#each files.files as f (f.path)}
            <li>
              <button class="file" class:selected={f.path === file} title={f.path} onclick={() => show(f.path)}>
                <span class="st {f.status}">{f.status}</span>
                <span class="path">{f.path.split('/').pop()} <span class="dir">{f.path.split('/').slice(0, -1).join('/')}</span></span>
                <span class="add">{f.add === null ? '' : `+${f.add}`}</span>
                <span class="del">{f.del === null ? '' : `−${f.del}`}</span>
              </button>
            </li>
          {/each}
        </ul>
        <div class="viewer">
          {#if !file}
            <p class="empty">{t('shell.gitPickFile')}</p>
          {:else}
            <div class="viewbar">
              <span class="path" title={file}>{file}</span>
              <button class="chip" aria-pressed={whole} disabled={!patch || patch.binary} onclick={() => (whole = !whole)}>{t('shell.gitWholeFile')}</button>
            </div>
            <div class="diff">
              {#if patch?.binary || (patch && !patch.hunks.length)}
                <p class="empty">{t('shell.gitBinary')}</p>
              {:else if patch}
                {@const at = files}
                {@const shown = file}
                <DiffView hunks={patch.hunks} {whole} content={() => call<string | null>('file', { rev: at.now, path: shown })} />
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    {/if}
  </section>
  </div>
</div>

<style>
  .git {
    flex: 1;
    display: flex;
    min-height: 0;
    min-width: 0;
    background: var(--bg-app);
    container-type: inline-size;
  }
  .cols {
    flex: 1;
    display: flex;
    min-height: 0;
    min-width: 0;
  }
  /* A narrow panel puts the commit under the history instead of beside it. */
  @container (max-width: 1050px) {
    .cols {
      display: grid;
      grid-template-columns: auto minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
    }
    .cols .side {
      grid-row: span 2;
    }
    .cols .detail {
      width: auto;
      max-width: none;
      min-width: 0;
      border-left: 0;
      border-top: 1px solid var(--border);
    }
  }
  button {
    font: inherit;
    color: inherit;
    background: none;
    border: 0;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  button:disabled {
    cursor: default;
    opacity: 0.5;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .filter {
    height: 28px;
    padding: 0 8px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: var(--bg-app);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    outline: none;
    min-width: 0;
  }
  .filter:focus {
    border-color: var(--border-focus);
  }
  .empty {
    margin: auto;
    padding: 30px;
    color: var(--text-faint);
    text-align: center;
  }
  .error {
    margin: 0;
    padding: 6px 12px;
    color: var(--err-text);
    background: var(--err-bg);
    font-size: 12px;
  }

  .side {
    width: 210px;
    flex: none;
    overflow: auto;
    padding: 10px 8px;
    border-right: 1px solid var(--border);
    background: var(--bg-sidebar);
    font-size: 12px;
  }
  .side .filter {
    width: 100%;
  }
  h3 {
    margin: 14px 6px 4px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-faint);
  }
  .fold {
    text-transform: inherit;
    letter-spacing: inherit;
  }
  .count {
    font-weight: 400;
  }
  .none {
    padding: 3px 6px;
    color: var(--text-faint);
  }
  .change {
    display: flex;
    gap: 7px;
    width: 100%;
    padding: 3px 6px;
    border-radius: 4px;
    font-family: var(--mono);
  }
  .fname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .change:hover {
    background: var(--surface-2);
  }
  .st {
    width: 12px;
    flex: none;
    text-align: center;
    font-weight: 600;
    color: var(--accent);
  }
  .st.A {
    color: var(--ok);
  }
  .st.D {
    color: var(--err);
  }
  .branch {
    display: flex;
    align-items: center;
    border-radius: 4px;
  }
  .branch:hover,
  .branch.followed {
    background: var(--surface-2);
  }
  .branch .name {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 4px 6px;
    font-family: var(--mono);
  }
  .branch.here .label {
    color: var(--text-strong);
    font-weight: 600;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
  }
  .tagdot {
    background: var(--surface-5);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .elsewhere {
    color: var(--background);
  }
  .sync {
    font: 10px var(--mono);
    color: var(--text-dim);
    white-space: nowrap;
  }
  .switch {
    display: none;
    margin-right: 4px;
    padding: 1px 7px;
    border-radius: 3px;
    font-size: 11px;
    background: var(--surface-4);
  }
  .branch:hover .switch,
  .branch:focus-within .switch {
    display: block;
  }
  .branch:hover .sync {
    display: none;
  }

  .history {
    flex: 1;
    min-width: 260px;
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    background: var(--bg-main);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    font-size: 12px;
    flex-wrap: wrap;
  }
  .toolbar .filter {
    flex: 1;
    min-width: 140px;
    max-width: 300px;
  }
  .head {
    font-family: var(--mono);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .seg {
    display: inline-flex;
    padding: 2px;
    border-radius: 5px;
    background: var(--surface-1);
  }
  .seg button {
    white-space: nowrap;
    padding: 2px 10px;
    border-radius: 4px;
    color: var(--text-muted);
  }
  .seg button.on {
    background: var(--surface-4);
    color: var(--text-strong);
  }
  .chip {
    padding: 3px 9px;
    border-radius: 4px;
    background: var(--surface-2);
    font-size: 12px;
    white-space: nowrap;
  }
  .chip:hover:not(:disabled),
  .chip[aria-pressed='true'] {
    background: var(--surface-4);
  }
  .rows {
    flex: 1;
    overflow: auto;
    position: relative;
    outline: none;
  }
  .graph {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 28px;
    padding-right: 10px;
    border-left: 2px solid transparent;
    white-space: nowrap;
    font-size: 13px;
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.025);
  }
  .row.selected {
    background: var(--surface-2);
    border-left-color: var(--accent);
  }
  .row.dim {
    opacity: 0.3;
  }
  .row.wip .subject {
    color: var(--accent-soft);
    font-style: italic;
  }
  .subject {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .who,
  .when,
  .hash {
    font-size: 12px;
    color: var(--text-dim);
  }
  .who {
    width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .when {
    flex: none;
    text-align: right;
  }
  @container (max-width: 640px) {
    .who {
      display: none;
    }
  }
  @container (max-width: 460px) {
    .hash {
      display: none;
    }
  }
  .hash {
    width: 56px;
    text-align: right;
    font-family: var(--mono);
    color: var(--text-faint);
  }
  .ref {
    display: inline-block;
    max-width: 140px;
    overflow: hidden;
    text-overflow: ellipsis;
    vertical-align: bottom;
    margin-right: 4px;
    padding: 0 6px;
    border-radius: 3px;
    font: 500 11px var(--mono);
    background: var(--ref);
    color: var(--ink);
  }
  .ref.remote {
    background: none;
    color: var(--ref);
    box-shadow: inset 0 0 0 1px var(--ref);
  }
  .ref.here::before {
    content: '● ';
    font-size: 8px;
  }
  .tagref {
    background: var(--surface-4);
    color: var(--text-2);
  }

  .detail {
    width: 34%;
    max-width: 760px;
    min-width: 300px;
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-left: 1px solid var(--border);
  }
  header {
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    margin: 0 0 6px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-strong);
  }
  .body {
    margin: 4px 0 6px;
    max-height: 90px;
    overflow: auto;
    white-space: pre-wrap;
    font-size: 12px;
    color: var(--text-muted);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-top: 2px;
    font-size: 12px;
    color: var(--text-dim);
  }
  .link {
    margin-left: 4px;
    font-family: var(--mono);
    color: var(--accent-link);
  }
  .files {
    flex: none;
    max-height: 35%;
    overflow: auto;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border);
  }
  .sum {
    display: flex;
    gap: 10px;
    padding: 0 6px 4px;
    font-size: 11px;
    color: var(--text-faint);
  }
  .file {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 3px 6px;
    border-radius: 4px;
    font: 12px var(--mono);
  }
  .file:hover {
    background: var(--surface-1);
  }
  .file.selected {
    background: var(--surface-3);
  }
  .file .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dir {
    color: var(--text-faint);
  }
  .add {
    color: var(--ok);
  }
  .del {
    color: var(--err);
  }
  .viewer {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .viewbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border);
    background: var(--bg-tabs);
  }
  .viewbar .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 12px var(--mono);
    color: var(--text-2);
  }
  .diff {
    flex: 1;
    overflow: auto;
  }
</style>
