import { defineStore } from 'pinia'

/** The statement dialog that's open, if any (FEAT-RECONCILE 3). One host in the shell renders it. */
export const useReconcileDialog = defineStore('reconcileDialog', {
  state: () => ({
    account: null as string | null,
  }),
  actions: {
    open(account: string) {
      this.account = account
    },
    close() {
      this.account = null
    },
  },
})
