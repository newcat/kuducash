import { defineStore } from 'pinia'

/**
 * The register's state for this session (M7b plan decision 12), in memory only: the date
 * of the last entry per account (FEAT-REGISTER 5.2.1) and the last register shown, where
 * `N` starts an entry from other views.
 */
export const useRegisterSession = defineStore('registerSession', {
  state: () => ({
    lastDate: {},
    lastRegister: null as string | null,
  }),
  actions: {
    rememberDate(account: string, date: string): void {
      this.lastDate = { ...this.lastDate, [account]: date }
    },
    shown(account: string): void {
      this.lastRegister = account
    },
  },
})
