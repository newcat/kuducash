import { defineStore } from 'pinia'

/**
 * The "which account?" dialog (FEAT-IMPORT-BANK 1.2, 1.4), when it is open. `source` is a
 * statement already chosen or dropped, which the import view then continues with.
 */
export const useTargetAccountDialog = defineStore('targetAccountDialog', {
  state: () => ({ open: false, source: null as string | null }),
  actions: {
    ask(source: string | null) {
      this.source = source
      this.open = true
    },
    close() {
      this.open = false
      this.source = null
    },
  },
})
