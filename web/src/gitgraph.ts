export type Commit = { hash: string; parents: string[]; author: string; date: string; subject: string; body: string }
export type Branch = { name: string; remote: boolean; hash: string; upstream: string; ahead: number; behind: number; against: string; worktree: string }
export type Graph = { head: string; hash: string; commits: Commit[]; branches: Branch[]; tags: { name: string; hash: string }[] }

// `to` is -1 when the parent is past the loaded commits: the line runs off the bottom.
export type Edge = { from: number; to: number; lane: number; first: boolean }

/** Lays commits (newest first, topological order) on lanes: each commit takes the lane that waits for it, its first parent keeps that lane, other parents open a new one. */
export function layout(list: { hash: string; parents: string[] }[]) {
  const index = new Map(list.map((c, i) => [c.hash, i]))
  const lanes: (string | null)[] = []
  const col: number[] = []
  const edges: Edge[] = []
  const free = () => {
    const at = lanes.indexOf(null)
    return at < 0 ? lanes.length : at
  }
  list.forEach((c, i) => {
    let k = lanes.indexOf(c.hash)
    if (k < 0) k = free()
    for (let j = 0; j < lanes.length; j++) if (lanes[j] === c.hash) lanes[j] = null
    col[i] = k
    lanes[k] = null
    c.parents.forEach((p, n) => {
      const to = index.get(p) ?? -1
      let lane = k
      if (to >= 0 && n === 0) lanes[k] = p
      else if (to >= 0) {
        lane = lanes.indexOf(p)
        if (lane < 0) lanes[(lane = free())] = p
      }
      edges.push({ from: i, to, lane, first: n === 0 })
    })
  })
  return { col, edges, lanes: Math.max(0, ...col) + 1 }
}

/** The branch each commit belongs to: the first branch that reaches it along first parents, the base branch first. */
export function owners(commits: Commit[], branches: Branch[], base: string) {
  const byHash = new Map(commits.map((c) => [c.hash, c]))
  const owner = new Map<string, string>()
  const name = (b: Branch) => (b.remote ? b.name.slice(b.name.indexOf('/') + 1) : b.name)
  const sorted = [...branches].sort((a, b) => Number(name(b) === base) - Number(name(a) === base) || Number(a.remote) - Number(b.remote))
  for (const b of sorted) {
    let h: string | undefined = b.hash
    while (h && byHash.has(h) && !owner.has(h)) {
      owner.set(h, name(b))
      h = byHash.get(h)!.parents[0]
    }
  }
  return owner
}

export function ancestors(commits: Commit[], tip: string) {
  const byHash = new Map(commits.map((c) => [c.hash, c]))
  const seen = new Set<string>()
  const stack = [tip]
  while (stack.length) {
    const h = stack.pop()!
    if (seen.has(h) || !byHash.has(h)) continue
    seen.add(h)
    stack.push(...byHash.get(h)!.parents)
  }
  return seen
}
