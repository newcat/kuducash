import { detectMac, navigatorLocales, type Platform } from './platform'

export function createWebPlatform(): Platform {
  return {
    mode: 'web',
    isMac: detectMac(),
    preferredLocales: navigatorLocales,
    setWindowTitle(title) {
      document.title = title
    },
    // The browser owns closing tabs; drafts are handled when the session ends.
    onCloseRequested: () => () => undefined,
    // Web mode uses the browser's zoom (UX-APP-SHELL 7.2).
    zoom: () => undefined,
    closeWindow: () => undefined,
    // Web mode has no folders or local files to choose (FEAT-BOOK-CREATE 6).
    chooseFolder: () => Promise.resolve(null),
    chooseBookFile: () => Promise.resolve(null),
    // Web mode uploads the file from the import flow instead (ADR 0012 decision 4).
    chooseImportFile: () => Promise.resolve(null),
    // Web mode uploads the statement from the import view instead.
    chooseStatementFile: () => Promise.resolve(null),
    openImportWindow: () => Promise.resolve(),
    onFileDrop: () => () => undefined,
    onOpenPending: () => () => undefined,
    // The browser can't clear the clipboard later, so the user is told to (NFR-SECURITY 2.4).
    async copySecret(text) {
      await navigator.clipboard.writeText(text)
      return 'manual'
    },
    async copyText(text) {
      await navigator.clipboard.writeText(text)
    },
    saveTextFile(defaultName, contents) {
      const url = URL.createObjectURL(new Blob([contents], { type: 'text/plain;charset=utf-8' }))
      const a = document.createElement('a')
      a.href = url
      a.download = defaultName
      a.click()
      URL.revokeObjectURL(url)
      return Promise.resolve(true)
    },
    print: () => {
      window.print()
    },
    showInFolder: () => undefined,
  }
}
