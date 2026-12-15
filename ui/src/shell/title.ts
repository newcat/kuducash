import type { ShellState } from '@/stores/shell'

// UX-APP-SHELL 9: a fixed pattern around names, never translated, never with amounts. An
// encrypted book's name isn't readable before unlock, so other states show only "KuduCash".
const APP = 'KuduCash'

/** The desktop window title. */
export function windowTitle(state: ShellState): string {
  return state.kind === 'open' ? `${state.book.name} — ${APP}` : APP
}

/** The document title: browser tabs and history entries name the view. */
export function documentTitle(state: ShellState, viewTitle: string | null): string {
  if (state.kind !== 'open') return APP
  return viewTitle ? `${viewTitle} · ${windowTitle(state)}` : windowTitle(state)
}
