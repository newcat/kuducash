import { defineStore } from 'pinia'

/**
 * The desktop's recent books (FEAT-BOOK-CREATE 4.2, UX-APP-SHELL 2.2): paths and names only,
 * never key material (NFR-SECURITY-AC20). Newest first, at most ten.
 */
export interface RecentBook {
  path: string
  name: string
}

export const RECENT_KEY = 'kuducash.recent.v1'
const MAX = 10

function load(): RecentBook[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]')
    if (!Array.isArray(parsed)) return []
    return parsed
      .filter(
        (e): e is RecentBook =>
          typeof e === 'object' &&
          e !== null &&
          typeof (e as RecentBook).path === 'string' &&
          typeof (e as RecentBook).name === 'string',
      )
      .map(({ path, name }) => ({ path, name }))
      .slice(0, MAX)
  } catch {
    return []
  }
}

function save(books: RecentBook[]): void {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(books))
  } catch {
    // Storage can be unavailable; the list still applies for this session.
  }
}

export const useRecentBooks = defineStore('recent', {
  state: () => ({ books: load() }),
  actions: {
    /** The book at `path` was opened: it moves to the top with its current name. */
    touch(path: string, name: string): void {
      this.books = [{ path, name }, ...this.books.filter((b) => b.path !== path)].slice(0, MAX)
      save(this.books)
    },
    /** "Remove from list": the file isn't touched (FEAT-BOOK-CREATE-AC12). */
    remove(path: string): void {
      this.books = this.books.filter((b) => b.path !== path)
      save(this.books)
    },
    nameOf(path: string): string | null {
      return this.books.find((b) => b.path === path)?.name ?? null
    },
  },
})
