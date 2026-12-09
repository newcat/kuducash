import type { ImportCheckDto, ImportGnucashDto } from '@/api/generated/types'

/**
 * The import flow's states (FEAT-IMPORT-GNUCASH 2), as a pure state machine:
 * `choose → checking → check (ready | blocked) → book → protection → importing → result |
 * failure`. Leaving the flow before the import runs discards the source (rule 2.1).
 */
export type FlowState =
  | { step: 'choose'; problem: string | null }
  | { step: 'checking'; source: string }
  | { step: 'check'; source: string; check: ImportCheckDto }
  | { step: 'book'; source: string; check: ImportCheckDto }
  | { step: 'protection'; source: string; check: ImportCheckDto }
  | { step: 'importing'; source: string; check: ImportCheckDto }
  | { step: 'result'; done: Extract<ImportGnucashDto, { kind: 'done' }> }
  | { step: 'failure'; mismatch: Extract<ImportGnucashDto, { kind: 'mismatch' }> }
  | { step: 'left' }

export type FlowEvent =
  | { type: 'chosen'; source: string }
  | { type: 'checked'; check: ImportCheckDto }
  /** The check failed (unreadable, too large, cancelled…): back to step 1 with its message. */
  | { type: 'check_failed'; problem: string | null }
  | { type: 'continue' }
  | { type: 'back' }
  | { type: 'choose_another' }
  | { type: 'import' }
  | { type: 'imported'; result: ImportGnucashDto }
  /** The import failed before writing finished (cancelled, folder…): back to protection. */
  | { type: 'import_failed' }
  | { type: 'cancel' }

export const initial = (source: string | null): FlowState =>
  source === null ? { step: 'choose', problem: null } : { step: 'checking', source }

/** The step number and indicator title (section 2.1: "Step 2 of 4: Check"). */
export function stepOf(s: FlowState): { n: 1 | 2 | 3 | 4; title: string } {
  switch (s.step) {
    case 'choose':
    case 'checking':
      return { n: 1, title: 'import.steps.choose' }
    case 'check':
      return { n: 2, title: 'import.steps.check' }
    case 'book':
      return { n: 3, title: 'import.steps.book' }
    default:
      return { n: 4, title: 'import.steps.protection' }
  }
}

/** The source to discard when leaving `s`: every state that holds one but hasn't imported. */
export function sourceOf(s: FlowState): string | null {
  return 'source' in s ? s.source : null
}

/** Whether `Esc` and Cancel may leave the flow from `s` (not while importing). */
export const canLeave = (s: FlowState) => s.step !== 'importing'

export function transition(s: FlowState, e: FlowEvent): FlowState {
  if (e.type === 'cancel') return canLeave(s) ? { step: 'left' } : s
  switch (s.step) {
    case 'choose':
      return e.type === 'chosen' ? { step: 'checking', source: e.source } : s
    case 'checking':
      if (e.type === 'checked') return { step: 'check', source: s.source, check: e.check }
      if (e.type === 'check_failed') return { step: 'choose', problem: e.problem }
      return s
    case 'check':
      if (e.type === 'continue' && s.check.ready) return { ...s, step: 'book' }
      if (e.type === 'choose_another') return { step: 'choose', problem: null }
      return s
    case 'book':
      if (e.type === 'continue') return { ...s, step: 'protection' }
      if (e.type === 'back') return { ...s, step: 'check' }
      return s
    case 'protection':
      if (e.type === 'import') return { ...s, step: 'importing' }
      if (e.type === 'back') return { ...s, step: 'book' }
      return s
    case 'importing':
      if (e.type === 'import_failed') return { ...s, step: 'protection' }
      if (e.type !== 'imported') return s
      switch (e.result.kind) {
        case 'done':
          return { step: 'result', done: e.result }
        // The file changed since step 2 and is now blocked (section 2.6, AC29).
        case 'blocked':
          return { step: 'check', source: s.source, check: e.result.check }
        case 'mismatch':
          return { step: 'failure', mismatch: e.result }
      }
      return s
    default:
      return s
  }
}
