import { defineStore } from 'pinia'

/**
 * Unfinished input of a view (UX-APP-SHELL 4.6, 4.7). Kept in memory for this session only:
 * drafts can hold financial data, so they are never written to storage.
 */
export interface Draft {
  /** The route that owns the draft, also where "Go to draft" leads. */
  route: string
  accountId: string | null
  accountName: string | null
  data: unknown
}

export const useDraftsStore = defineStore('drafts', {
  state: (): { byRoute: Record<string, Draft> } => ({ byRoute: {} }),
  getters: {
    count: (s): number => Object.keys(s.byRoute).length,
    accountsWithDrafts: (s): ReadonlySet<string> =>
      new Set(Object.values(s.byRoute).flatMap((d) => (d.accountId ? [d.accountId] : []))),
    first: (s): Draft | undefined => Object.values(s.byRoute)[0],
  },
  actions: {
    put(d: Draft): void {
      this.byRoute = { ...this.byRoute, [d.route]: d }
    },
    get(route: string): Draft | undefined {
      return this.byRoute[route]
    },
    discard(route: string): void {
      const { [route]: _gone, ...rest } = this.byRoute
      this.byRoute = rest
    },
    discardAll(): void {
      this.byRoute = {}
    },
  },
})
