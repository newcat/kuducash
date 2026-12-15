import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, type ComputedRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { PreviewDto } from '@/api/generated/types'
import { queryKeys } from '@/api/queries'
import { useToast } from '@/design-system/components/toast'
import { msg } from '@/i18n/msg'
import { useFailureReport } from '@/shell/session'
import { useConnectionStore } from '@/stores/connection'

export interface UndoRedo {
  /** The translated preview, e.g. "Deleted transaction 'REWE Markt'"; empty without one. */
  undoSummary: ComputedRef<string>
  redoSummary: ComputedRef<string>
  undoLabel: ComputedRef<string>
  redoLabel: ComputedRef<string>
  canUndo: ComputedRef<boolean>
  canRedo: ComputedRef<boolean>
  undo(): Promise<void>
  redo(): Promise<void>
}

/** Undo and redo with their previews (UX-APP-SHELL 5.4, DOM-HISTORY peek_undo / peek_redo). */
export function useUndoRedo(enabled: () => boolean = () => true): UndoRedo {
  const client = useClient()
  const queryClient = useQueryClient()
  const { t } = useI18n()
  const connection = useConnectionStore()
  const report = useFailureReport()
  const peek = (op: 'peek_undo' | 'peek_redo', key: readonly string[]) =>
    useQuery<PreviewDto | null, KuduCashError>({
      queryKey: key,
      queryFn: () => client.call(op, {}, { background: true }),
      enabled: computed(enabled),
      refetchOnWindowFocus: true,
    })
  const undoPeek = peek('peek_undo', queryKeys.peekUndo)
  const redoPeek = peek('peek_redo', queryKeys.peekRedo)
  const summary = (p: PreviewDto | null | undefined) =>
    p ? t(p.summary.key, p.summary.params) : ''
  const label = (base: string, withSummary: string, p: PreviewDto | null | undefined) =>
    p ? t(withSummary, { summary: summary(p) }) : t(base)

  const refresh = async () => {
    // Every query may show what changed; the peeks certainly do.
    await queryClient.invalidateQueries()
  }
  // Undo changes the book: refused while the server is unreachable (UX-APP-SHELL 11.2), and a
  // failure is reported, never left as an unhandled rejection.
  const change = async (op: 'undo' | 'redo') => {
    try {
      if (connection.readOnly) throw new KuduCashError(connection.blockedCode)
      await client.call(op, {})
      await refresh()
    } catch (e) {
      report(e)
    }
  }
  return {
    undoSummary: computed(() => summary(undoPeek.data.value)),
    redoSummary: computed(() => summary(redoPeek.data.value)),
    undoLabel: computed(() =>
      label(msg('command.history.undo'), msg('command.history.undo_summary'), undoPeek.data.value),
    ),
    redoLabel: computed(() =>
      label(msg('command.history.redo'), msg('command.history.redo_summary'), redoPeek.data.value),
    ),
    canUndo: computed(() => !!undoPeek.data.value),
    canRedo: computed(() => !!redoPeek.data.value),
    undo: () => change('undo'),
    redo: () => change('redo'),
  }
}

// The shell installs its undo here, so features can offer Undo from anywhere (UX-PRINCIPLES P5).
let installed: { undo: () => Promise<void>; t: (key: string) => string } | null = null

/** Called by the shell with its undo and translator; null uninstalls. */
export function installUndo(
  i: { undo: () => Promise<void>; t: (key: string) => string } | null,
): void {
  installed = i
}

/** A toast whose Undo action undoes the latest change (UX-PRINCIPLES-AC3 infrastructure). */
export function showUndoToast(text: string): void {
  const undo = installed
  if (!undo) return
  useToast().show({
    text,
    action: {
      label: undo.t(msg('command.history.undo')),
      run: async () => {
        await undo.undo()
      },
    },
  })
}
