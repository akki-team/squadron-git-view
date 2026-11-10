// What GitPanel took from Squadron (invoke, i18n, ask/message), rebuilt on the extension page bridge.
import { strings } from './strings'

declare const squadron: { send: (value: unknown) => void; on: (listener: (message: any) => void) => void }

const lang = navigator.language.toLowerCase().startsWith('fr') ? 'fr' : 'en'
export const tag = () => lang

const plural = new Intl.PluralRules(lang)
export function t(key: string, vars: Record<string, unknown> = {}): string {
  let found: any = key.split('.').reduce((at: any, part) => at?.[part], strings[lang]) ?? key
  if (typeof found === 'object') found = found[plural.select(Number(vars.count ?? 0))] ?? found.other
  return String(found).replace(/\{(\w+)\}/g, (all, name) => (name in vars ? String(vars[name]) : all))
}

export const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e))

// Every open Git panel gets every answer: a prefix keeps this page's ones apart.
const prefix = Math.random().toString(36).slice(2)
let next = 0
const waiting = new Map<string, { resolve: (v: any) => void; reject: (e: unknown) => void }>()
const refreshers = new Set<() => void>()

squadron.on((message) => {
  if (message?.event === 'refresh') return refreshers.forEach((f) => f())
  const call = waiting.get(message?.id)
  if (!call) return
  waiting.delete(message.id)
  if (message.ok) call.resolve(message.result)
  else call.reject(new Error(message.error))
})

export function call<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
  const id = `${prefix}-${++next}`
  return new Promise<T>((resolve, reject) => {
    waiting.set(id, { resolve, reject })
    squadron.send({ id, call: name, args })
  })
}

/** Runs `f` when an agent finishes its turn or waits: it may have committed or switched. */
export function onRefresh(f: () => void) {
  refreshers.add(f)
  return () => refreshers.delete(f)
}

type Options = { title?: string; kind?: 'warning' | 'error'; okLabel?: string; cancelLabel?: string }

function dialog(text: string, { title, kind, okLabel = 'OK', cancelLabel }: Options): Promise<boolean> {
  const box = document.createElement('dialog')
  box.className = `ask ${kind ?? ''}`
  const h = document.createElement('h2')
  h.textContent = title ?? ''
  const p = document.createElement('p')
  p.textContent = text
  const bar = document.createElement('div')
  bar.className = 'buttons'
  box.append(h, p, bar)
  document.body.append(box)
  return new Promise((resolve) => {
    const done = (answer: boolean) => {
      box.remove()
      resolve(answer)
    }
    if (cancelLabel) {
      const no = document.createElement('button')
      no.textContent = cancelLabel
      no.onclick = () => done(false)
      bar.append(no)
    }
    const yes = document.createElement('button')
    yes.className = 'primary'
    yes.textContent = okLabel
    yes.onclick = () => done(true)
    bar.append(yes)
    box.addEventListener('cancel', (e) => {
      e.preventDefault()
      done(false)
    })
    box.showModal()
    yes.focus()
  })
}

export const ask = (text: string, options: Options) => dialog(text, options)
export const message = (text: string, options: Options) => dialog(text, options).then(() => undefined)
