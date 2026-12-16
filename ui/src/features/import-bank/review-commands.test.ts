// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import { reviewCommands, type ReviewOps } from './review-commands'

const ops = (over: Partial<ReviewOps> = {}): ReviewOps => ({
  canSetCategory: () => true,
  setCategory: vi.fn(),
  canAcceptSuggestion: () => true,
  acceptSuggestion: vi.fn(),
  canSkip: () => true,
  skip: vi.fn(),
  canInclude: () => true,
  include: vi.fn(),
  canChoose: () => true,
  choose: vi.fn(),
  canCommit: () => true,
  commit: vi.fn(),
  ...over,
})
const byId = (o: ReviewOps, id: string) => reviewCommands(o).find((c) => c.id === id)!

describe('the review commands', () => {
  it('FEAT-IMPORT-BANK-AC12: the commands, shortcuts and context of the spec', () => {
    const cs = reviewCommands(ops())
    expect(cs.map((c) => [c.id, c.shortcut, c.context])).toEqual([
      ['import.setCategory', 'K', 'view:import'],
      ['import.acceptSuggestion', 'A', 'view:import'],
      ['import.skip', 'Delete', 'view:import'],
      ['import.include', 'Shift+Delete', 'view:import'],
      ['import.keepMine', '1', 'view:import'],
      ['import.useBank', '2', 'view:import'],
      ['import.notAMatch', '3', 'view:import'],
      ['import.commit', 'Mod+Enter', 'view:import'],
    ])
  })

  it('each command is available only when the review says so, and runs its operation', async () => {
    const o = ops({ canSkip: () => false, canCommit: () => false })
    expect(byId(o, 'import.setCategory').available()).toBe(true)
    expect(byId(o, 'import.skip').available()).toBe(false)
    expect(
      byId(ops({ canAcceptSuggestion: () => false }), 'import.acceptSuggestion').available(),
    ).toBe(false)
    expect(byId(o, 'import.commit').available()).toBe(false)
    await byId(o, 'import.setCategory').run()
    await byId(o, 'import.include').run()
    await byId(o, 'import.commit').run()
    await byId(o, 'import.acceptSuggestion').run()
    expect(o.acceptSuggestion).toHaveBeenCalledOnce()
    expect(o.setCategory).toHaveBeenCalledOnce()
    expect(o.include).toHaveBeenCalledOnce()
    expect(o.commit).toHaveBeenCalledOnce()
  })
})
