import { readonly, ref, type Ref } from 'vue'

export interface ToastInput {
  text: string
  tone?: 'info' | 'success' | 'warning' | 'danger'
  action?: { label: string; run: () => void | Promise<void> }
  durationMs?: number
}

export interface ToastState extends ToastInput {
  id: string
  durationMs: number
}

/** UX-DESIGN-SYSTEM §11: 5 s by default, at least 8 s with an action, at most 3 visible. */
export const DEFAULT_DURATION_MS = 5000
export const ACTION_MIN_DURATION_MS = 8000
export const MAX_VISIBLE = 3

const toasts = ref<ToastState[]>([])
let next = 0

function show(input: ToastInput): string {
  const id = `toast-${String(++next)}`
  const asked = input.durationMs ?? DEFAULT_DURATION_MS
  const durationMs = input.action ? Math.max(asked, ACTION_MIN_DURATION_MS) : asked
  toasts.value = [...toasts.value, { ...input, id, durationMs }].slice(-MAX_VISIBLE)
  return id
}

function dismiss(id: string): void {
  toasts.value = toasts.value.filter((t) => t.id !== id)
}

/** The app's toasts; one queue shared by every caller and the OToastHost. */
export function useToast(): {
  show: typeof show
  dismiss: typeof dismiss
  toasts: Readonly<Ref<readonly ToastState[]>>
} {
  return { show, dismiss, toasts: readonly(toasts) }
}

/** For tests. */
export function resetToasts(): void {
  toasts.value = []
}
