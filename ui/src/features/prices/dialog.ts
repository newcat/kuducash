import { defineStore } from 'pinia'
import type { DateText, PriceListRowDto } from '@/api/generated/types'

/** What opens the Add a price / Edit price dialog (FEAT-PRICES 5). One host in the shell renders it. */
export type PriceDialogRequest =
  | { mode: 'add'; commodity: string | null; date: DateText | null }
  | { mode: 'edit'; row: PriceListRowDto }

export const usePriceDialog = defineStore('priceDialog', {
  state: () => ({ request: null as PriceDialogRequest | null }),
  actions: {
    openAdd(opts: { commodity?: string; date?: DateText } = {}) {
      this.request = { mode: 'add', commodity: opts.commodity ?? null, date: opts.date ?? null }
    },
    openEdit(row: PriceListRowDto) {
      this.request = { mode: 'edit', row }
    },
    close() {
      this.request = null
    },
  },
})
