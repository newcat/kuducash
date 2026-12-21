import type { Platform } from './platform'

/** A platform for tests: records titles and zoom steps; close requests go to `requestClose`. */
export function createFakePlatform(over: Partial<Platform> = {}): Platform & {
  titles: string[]
  zoomSteps: string[]
  requestClose: () => Promise<boolean>
} {
  const titles: string[] = []
  const zoomSteps: string[] = []
  let closeHandler: (() => Promise<boolean>) | null = null
  return {
    mode: 'web',
    isMac: false,
    preferredLocales: () => ['en-US'],
    setWindowTitle: (t) => titles.push(t),
    onCloseRequested(h) {
      closeHandler = h
      return () => {
        closeHandler = null
      }
    },
    zoom: (s) => zoomSteps.push(s),
    closeWindow: () => undefined,
    chooseFolder: () => Promise.resolve(null),
    chooseBookFile: () => Promise.resolve(null),
    chooseImportFile: () => Promise.resolve(null),
    chooseStatementFile: () => Promise.resolve(null),
    openImportWindow: () => Promise.resolve(),
    onFileDrop: () => () => undefined,
    onOpenPending: () => () => undefined,
    copySecret: () => Promise.resolve('manual'),
    copyText: () => Promise.resolve(),
    saveTextFile: () => Promise.resolve(true),
    print: () => undefined,
    showInFolder: () => undefined,
    titles,
    zoomSteps,
    requestClose: () => (closeHandler ? closeHandler() : Promise.resolve(true)),
    ...over,
  }
}
