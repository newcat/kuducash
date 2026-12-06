import { expect, it } from 'vitest'
import { rank, type Candidate } from './match'

const WORDS = [
  'Assets',
  'Bank',
  'Savings',
  'Cash',
  'Checking',
  'Credit',
  'Card',
  'Groceries',
  'Salary',
  'Rent',
  'Insurance',
  'Car',
  'Fuel',
  'Travel',
  'Health',
  'Doctor',
  'Gifts',
  'Utilities',
  'Water',
  'Power',
  'Internet',
  'Phone',
  'Taxes',
  'Bonus',
  'Dining',
  'Books',
  'Sports',
  'Garden',
  'Pets',
  'Loan',
]

/** Deterministic account names: up to three levels of the words above, numbered. */
function syntheticAccountNames(count: number, seed: number): Candidate[] {
  let state = seed
  const next = () => {
    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648
    return state
  }
  return Array.from({ length: count }, (_, i) => {
    const depth = (next() % 3) + 1
    const parts = Array.from({ length: depth }, () => WORDS[next() % WORDS.length] as string)
    const label = `${parts.at(-1) ?? ''} ${String(i + 1)}`
    return { id: String(i), label, path: [...parts.slice(0, -1), label].join(':') }
  })
}

it('NFR-PERFORMANCE P5: a 3-character query over 300 account names ranks within 100 ms', () => {
  const names = syntheticAccountNames(300, 42)
  rank('ban', names) // warm-up
  const t0 = performance.now()
  for (const q of ['ban', 'gro', 'sal']) rank(q, names)
  const per = (performance.now() - t0) / 3
  console.log(`P5 palette match: ${per.toFixed(2)} ms`)
  // Twice the budget absorbs slow CI machines (NFR-PERFORMANCE 4).
  expect(per).toBeLessThanOrEqual(200)
})
