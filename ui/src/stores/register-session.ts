import { defineStore } from 'pinia'

/**
 * The register's state for this session (M7b plan decision 12), in memory only: the date
 * of the last entry per account (FEAT-REGISTER 5.2.1) and the last register shown, where
 * `N` starts an entry from other views.
 */
export const useRegisterSession = defineStore('registerSession', {
  state: (): {
    lastDate: Record<string, string>
    lastRegister: string | null
    pendingNew: boolean
  } => ({
    lastDate: {},
    lastRegister: null,
    /** `N` asked for an entry; the register's entry row takes it and focuses itself. */
    pendingNew: false,
  }),
  actions: {
    rememberDate(account: string, date: string): void {
      this.lastDate = { ...this.lastDate, [account]: date }
    },
    shown(account: string): void {
      this.lastRegister = account
    },
    requestNew(): void {
      this.pendingNew = true
    },
    /** Takes a pending request; true when there was one. */
    takeNew(): boolean {
      const pending = this.pendingNew
      this.pendingNew = false
      return pending
    },
  },
})
