import { defineStore } from 'pinia'

/** The account dialog that's open, if any. One host in the shell renders it. */
export type AccountDialogState =
  | {
      kind: 'add'
      category: boolean
      parent: string | null
      /** The name typed where the dialog was opened from. */
      name?: string
      /** The security the new account is for (FEAT-COMMODITIES 3.4). */
      security?: string
      /** Opened from an entry: creating returns there instead of opening the account. */
      returnTo?: 'entry'
    }
  | { kind: 'edit'; id: string }
  | { kind: 'move'; id: string }
  | { kind: 'delete'; id: string; merge: boolean }

/** Who waits for the account an entry asked for: resolved with its id, or null. */
let forEntry: ((id: string | null) => void) | null = null

/** Commands, the tree and views open account dialogs through this store. */
export const useAccountDialogs = defineStore('accountDialogs', {
  state: () => ({
    open: null as AccountDialogState | null,
    /** The tree row whose name is being edited inline (§2.5). */
    renaming: null as string | null,
  }),
  actions: {
    openAdd(opts: { category?: boolean; parent?: string; security?: string } = {}) {
      this.open = {
        kind: 'add',
        category: opts.category ?? false,
        parent: opts.parent ?? null,
        ...(opts.security === undefined ? {} : { security: opts.security }),
      }
    },
    /**
     * "Create category…" from an entry (FEAT-REGISTER 5.7, FEAT-ACCOUNTS 2.4): the add dialog
     * with the typed name; resolves with the new account's id, or null when cancelled.
     */
    openAddForEntry(opts: { category?: boolean; name?: string } = {}): Promise<string | null> {
      forEntry?.(null)
      this.open = {
        kind: 'add',
        category: opts.category ?? false,
        parent: null,
        ...(opts.name === undefined ? {} : { name: opts.name }),
        returnTo: 'entry',
      }
      return new Promise((resolve) => {
        forEntry = resolve
      })
    },
    /** The entry's dialog ended: with the created account, or null. */
    settleForEntry(id: string | null) {
      const waiting = forEntry
      forEntry = null
      waiting?.(id)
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
      this.settleForEntry(null)
    },
  },
})
