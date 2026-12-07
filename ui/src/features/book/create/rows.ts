import type { DecimalText } from '@/api/generated/types'
import { accountType, defaultDirection, type Direction } from '@/features/accounts/account-types'

/** One row of step 3 (FEAT-BOOK-CREATE 2, Your accounts). */
export interface AccountRow {
  id: number
  type: string
  name: string
  currency: string
  amount: DecimalText | null
  direction: Direction
  /** False while the balance can't be parsed. */
  amountValid: boolean
}

let nextId = 1
export function newRow(type: string, name: string, currency: string): AccountRow {
  return {
    id: nextId++,
    type,
    name,
    currency,
    amount: null,
    direction: defaultDirection(accountType(type)),
    amountValid: true,
  }
}

/** The key names are compared by: case and Unicode form ignored (DOM-ACCOUNT rule 6). */
export function nameKey(name: string): string {
  return name.trim().normalize('NFC').toLocaleLowerCase()
}

/** Ids of named rows whose name repeats an earlier row's (all accounts are top level here). */
export function duplicateRows(rows: readonly AccountRow[]): Set<number> {
  const seen = new Set<string>()
  const out = new Set<number>()
  for (const r of rows) {
    const key = nameKey(r.name)
    if (key === '') continue
    if (seen.has(key)) out.add(r.id)
    seen.add(key)
  }
  return out
}
