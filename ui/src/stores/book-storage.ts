/**
 * Per-book state on this device (UX-APP-SHELL 3.1.5, 6.2), under `ocash.book.<book_id>.v1`:
 * one object whose fields belong to different parts of the shell.
 */
export interface BookDeviceState {
  expanded?: string[]
  recent?: string[]
}

const keyOf = (bookId: string) => `ocash.book.${bookId}.v1`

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
