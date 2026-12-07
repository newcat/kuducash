import { defineStore } from 'pinia'
import type { DateText, RowStatusDto } from '@/api/generated/types'

/** The Period choices of the register's filter bar (FEAT-REGISTER 9.1). */
export type PeriodChoice =
  | 'all'
  | 'this_month'
  | 'last_month'
  | 'this_year'
  | 'last_year'
  | 'this_fiscal_year'
  | 'last_fiscal_year'
  | 'custom'

/** One register's filter, as the filter bar shows it. */
export interface RegisterFilterState {
  period: PeriodChoice
  custom: { from: DateText | null; to: DateText | null }
  text: string
  status: RowStatusDto | null
}

export const EMPTY_FILTER: Readonly<RegisterFilterState> = Object.freeze({
  period: 'all',
  custom: Object.freeze({ from: null, to: null }),
  text: '',
  status: null,
})

/**
 * Register filters per account, for this session only (FEAT-REGISTER 9.3). They can hold
 * financial text, so they are never written to storage.
 */
export const useRegisterFilters = defineStore('registerFilters', {
  state: (): { byAccount: Record<string, RegisterFilterState> } => ({ byAccount: {} }),
  actions: {
    get(account: string): RegisterFilterState {
      return this.byAccount[account] ?? { ...EMPTY_FILTER, custom: { ...EMPTY_FILTER.custom } }
    },
    set(account: string, filter: RegisterFilterState): void {
      this.byAccount = { ...this.byAccount, [account]: filter }
    },
    clear(account: string): void {
      const { [account]: _gone, ...rest } = this.byAccount
      this.byAccount = rest
    },
  },
})
