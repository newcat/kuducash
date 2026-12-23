import { defineStore } from 'pinia'

/** The security dialog that's open, if any. One host in the shell renders it. */
export type SecurityDialogState =
  { kind: 'add' } | { kind: 'edit'; id: string } | { kind: 'delete'; id: string }

/** Commands and views open the security dialogs through this store. */
export const useSecurityDialogs = defineStore('securityDialogs', {
  state: () => ({ open: null as SecurityDialogState | null }),
  actions: {
    openAdd() {
      this.open = { kind: 'add' }
    },
    openEdit(id: string) {
      this.open = { kind: 'edit', id }
    },
    openDelete(id: string) {
      this.open = { kind: 'delete', id }
    },
    close() {
      this.open = null
    },
  },
})
