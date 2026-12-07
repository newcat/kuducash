import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { RECENT_KEY, useRecentBooks } from './recent'

describe('recent books', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('FEAT-BOOK-CREATE-AC12: eleven books keep the ten newest, newest first; remove leaves others', () => {
    const recent = useRecentBooks()
    for (let i = 1; i <= 11; i++) recent.touch(`/b/${String(i)}.ocash`, `Book ${String(i)}`)
    expect(recent.books).toHaveLength(10)
    expect(recent.books[0]).toEqual({ path: '/b/11.ocash', name: 'Book 11' })
    expect(recent.books.at(-1)?.path).toBe('/b/2.ocash')
    recent.remove('/b/5.ocash')
    expect(recent.books.map((b) => b.path)).not.toContain('/b/5.ocash')
    expect(recent.books).toHaveLength(9)
    // Opening a listed book again moves it to the top without a duplicate.
    recent.touch('/b/3.ocash', 'Renamed')
    expect(recent.books[0]).toEqual({ path: '/b/3.ocash', name: 'Renamed' })
    expect(recent.books.filter((b) => b.path === '/b/3.ocash')).toHaveLength(1)
    expect(recent.nameOf('/b/3.ocash')).toBe('Renamed')
    expect(recent.nameOf('/b/nope.ocash')).toBeNull()
    // It survives a reload.
    setActivePinia(createPinia())
    expect(useRecentBooks().books[0]?.path).toBe('/b/3.ocash')
  })

  it('NFR-SECURITY-AC20: recent books store holds only paths and names', () => {
    const recent = useRecentBooks()
    recent.touch('/b/Home.ocash', 'Home')
    const stored: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? 'null')
    expect(stored).toEqual([{ path: '/b/Home.ocash', name: 'Home' }])
  })

  it('ignores malformed stored entries', () => {
    localStorage.setItem(
      RECENT_KEY,
      JSON.stringify([{ path: 1 }, { path: '/a.ocash', name: 'A' }, 'x']),
    )
    expect(useRecentBooks().books).toEqual([{ path: '/a.ocash', name: 'A' }])
    localStorage.setItem(RECENT_KEY, '{broken')
    setActivePinia(createPinia())
    expect(useRecentBooks().books).toEqual([])
  })
})
