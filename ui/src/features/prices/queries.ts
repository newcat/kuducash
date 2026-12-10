/** Query keys of the prices views (FEAT-PRICES). */
export const pricesKeys = {
  all: ['prices'] as const,
  update: (date: string, showAll: boolean) => ['prices', 'update', date, showAll] as const,
  list: (commodity: string, userOnly: boolean) => ['prices', 'list', commodity, userOnly] as const,
  row: (commodity: string, date: string) => ['prices', 'row', commodity, date] as const,
}
