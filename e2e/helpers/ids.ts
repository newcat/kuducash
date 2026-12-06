/** Account ids of the e2e book: `Uuid::from_u128(n)` in make-e2e-book's ACCOUNTS order. */
const id = (n: number) => `00000000-0000-0000-0000-${n.toString(16).padStart(12, '0')}`

export const IDS = {
  checking: id(1),
  savings: id(2),
  cash: id(3),
  aerzte: id(4),
  auto: id(5),
  bank10: id(6),
  bank2: id(7),
  creditCard: id(8),
  salary: id(9),
  food: id(10),
  groceries: id(11),
  oldSavings: id(12),
  adjustments: id(13),
  openingBalances: id(14),
} as const
