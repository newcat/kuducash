import { defineStore } from 'pinia'

/** The account dialog that's open, if any. One host in the shell renders it. */
export type AccountDialogState =
  | { kind: 'add'; category: boolean; parent: string | null }
  | { kind: 'edit'; id: string }
  | { kind: 'move'; id: string }
  | { kind: 'delete'; id: string; merge: boolean }

/** Commands, the tree and views open account dialogs through this store. */
export const useAccountDialogs = defineStore('accountDialogs', {
  state: () => ({
    open: null as AccountDialogState | null,
    /** The tree row whose name is being edited inline (§2.5). */
    renaming: null as string | null,
  }),
  actions: {
    openAdd(opts: { category?: boolean; parent?: string } = {}) {
      this.open = { kind: 'add', category: opts.category ?? false, parent: opts.parent ?? null }
    },
    openEdit(id: string) {
      this.open = { kind: 'edit', id }
    },
    openMove(id: string) {
      this.open = { kind: 'move', id }
    },
    openDelete(id: string, opts: { merge?: boolean } = {}) {
      this.open = { kind: 'delete', id, merge: opts.merge ?? false }
    },
    startRename(id: string) {
      this.renaming = id
    },
    close() {
      this.open = null
    },
  },
})
