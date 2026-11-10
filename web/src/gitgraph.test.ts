import { describe, expect, it } from 'vitest'
import { ancestors, layout, owners, type Branch, type Commit } from './gitgraph'

const c = (hash: string, ...parents: string[]): Commit => ({ hash, parents, author: '', date: '', subject: hash, body: '' })
const b = (name: string, hash: string, remote = false): Branch => ({ name, hash, remote, upstream: '', ahead: 0, behind: 0, against: '', worktree: '' })

// m merges f into a; f branches off r; o is older than the loaded commits.
const commits = [c('m', 'a', 'f'), c('f', 'r'), c('a', 'r'), c('r', 'o')]

describe('layout', () => {
  it('keeps the first parent on the lane and opens a lane for a merged branch', () => {
    const { col, edges, lanes } = layout(commits)
    expect(col).toEqual([0, 1, 0, 0])
    expect(lanes).toBe(2)
    expect(edges).toEqual([
      { from: 0, to: 2, lane: 0, first: true },
      { from: 0, to: 1, lane: 1, first: false },
      { from: 1, to: 3, lane: 1, first: true },
      { from: 2, to: 3, lane: 0, first: true },
      { from: 3, to: -1, lane: 0, first: true },
    ])
  })
})

describe('owners', () => {
  it('gives shared history to the base branch and the rest to the branch that reaches it', () => {
    const owner = owners(commits, [b('feat', 'f'), b('origin/main', 'm', true), b('main', 'a')], 'main')
    expect(Object.fromEntries(owner)).toEqual({ m: 'main', a: 'main', r: 'main', f: 'feat' })
  })
})

describe('ancestors', () => {
  it('follows every parent', () => {
    expect([...ancestors(commits, 'f')].sort()).toEqual(['f', 'r'])
  })
})
