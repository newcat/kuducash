import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { KuduCashClient } from '@/api/client'
import { detectMac, navigatorLocales, type Platform } from './platform'

/** Runs a Tauri subscription, unsubscribing even when it resolves after the caller stopped. */
function subscribe(start: () => Promise<() => void>): () => void {
  let unlisten: (() => void) | null = null
  let cancelled = false
  void start().then((u) => {
    if (cancelled) u()
    else unlisten = u
  })
  return () => {
    cancelled = true
    unlisten?.()
  }
}

/** Failures of OS conveniences are logged by the core; the UI goes on. */
const ignore = () => undefined

const ZOOM_STEPS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]

/** `t` translates the open dialog's filter names; it's read when the dialog opens. */
export function createDesktopPlatform(
  client: KuduCashClient,
  t: (key: string) => string,
): Platform {
  let zoomIndex = ZOOM_STEPS.indexOf(1)
  return {
    mode: 'desktop',
    isMac: detectMac(),
    // The webview reports the OS UI language (M5 plan, decision 8).
    preferredLocales: navigatorLocales,
    setWindowTitle(title) {
      document.title = title
      void getCurrentWindow().setTitle(title)
    },
    onCloseRequested(handler) {
      return subscribe(() =>
        getCurrentWindow().onCloseRequested(async (event) => {
          event.preventDefault()
          if (await handler()) await getCurrentWindow().destroy()
        }),
      )
    },
    closeWindow() {
      void getCurrentWindow().destroy()
    },
    async chooseFolder(current) {
      return (await client.call('choose_folder', { current })).path
    },
    async chooseBookFile() {
      const req = { book_files: t('book.open.filter_books'), all_files: t('book.open.filter_all') }
      return (await client.call('choose_book_file', req)).path
    },
    async chooseImportFile() {
      const req = {
        gnucash_files: t('import.filter_gnucash'),
        all_files: t('book.open.filter_all'),
      }
      return (await client.call('choose_import_file', req)).path
    },
    async chooseStatementFile() {
      const req = {
        statement_files: t('import_bank.filter_statements'),
        all_files: t('book.open.filter_all'),
      }
      return (await client.call('choose_statement_file', req)).path
    },
    async openImportWindow(path) {
      await client.call('open_import_window', { path })
    },
    onFileDrop(handler) {
      return subscribe(() =>
        getCurrentWebview().onDragDropEvent((event) => {
          if (event.payload.type === 'drop') handler(event.payload.paths)
        }),
      )
    },
    onOpenPending(handler) {
      return subscribe(() =>
        getCurrentWindow().listen('KuduCash://open-pending', () => {
          handler()
        }),
      )
    },
    async copySecret(text) {
      await client.call('copy_secret', { text })
      return 'clears'
    },
    // The webview's own clipboard, written on the user's click. The clipboard-manager plugin
    // is only used by the core (`copy_secret`), which clears secrets; this text isn't secret.
    async copyText(text) {
      await navigator.clipboard.writeText(text)
    },
    async saveTextFile(defaultName, contents) {
      return (await client.call('save_recovery_key', { default_name: defaultName, contents })).saved
    },
    print() {
      client.call('print_window', {}).catch(ignore)
    },
    showInFolder(path) {
      client.call('show_in_folder', { path }).catch(ignore)
    },
    zoom(step) {
      if (step === 'reset') zoomIndex = ZOOM_STEPS.indexOf(1)
      else if (step === 'in') zoomIndex = Math.min(zoomIndex + 1, ZOOM_STEPS.length - 1)
      else zoomIndex = Math.max(zoomIndex - 1, 0)
      void getCurrentWebview().setZoom(ZOOM_STEPS[zoomIndex] ?? 1)
    },
  }
}
