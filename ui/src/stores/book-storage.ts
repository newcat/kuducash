/**
 * Per-book state on this device (UX-APP-SHELL 3.1.5, 6.2), under `kuducash.book.<book_id>.v1`:
 * one object whose fields belong to different parts of the shell.
 */
export interface BookDeviceState {
  expanded?: string[]
  recent?: string[]
  /** The last open-state route, to return to after opening or unlocking (UX-APP-SHELL 4.4). */
  lastRoute?: string
  /** The report viewed last (FEAT-REPORTS-BASIC 2.5); checked where it is read. */
  lastReport?: string
  /** Its period as the route's query: `period`, and `from` and `to` for a custom one. */
  reportPeriod?: Record<string, string>
}

const keyOf = (bookId: string) => `kuducash.book.${bookId}.v1`

export function readBookState(bookId: string): BookDeviceState {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(keyOf(bookId)) ?? 'null')
    // Fields are checked where they're read (stringList).
    return typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed) ? parsed : {}
  } catch {
    return {}
  }
}

/** Replaces some fields and keeps the others. */
export function writeBookState(bookId: string, patch: BookDeviceState): void {
  try {
    localStorage.setItem(keyOf(bookId), JSON.stringify({ ...readBookState(bookId), ...patch }))
  } catch {
    // Storage can be unavailable; the state still applies for this session.
  }
}

/** The string entries of a stored list, or null when it isn't a list. */
export function stringList(v: unknown): string[] | null {
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : null
}

/** A stored in-app path, or null when it's missing or could lead off the app. */
export function safeRoute(v: unknown): string | null {
  return typeof v === 'string' && v.startsWith('/') && !v.startsWith('//') && !v.includes('\\')
    ? v
    : null
}

/** Where opening or unlocking `bookId` lands: the kept route, its last route, or Overview. */
export function routeAfterOpen(bookId: string, next: unknown = null): string {
  return safeRoute(next) ?? safeRoute(readBookState(bookId).lastRoute) ?? '/overview'
}
