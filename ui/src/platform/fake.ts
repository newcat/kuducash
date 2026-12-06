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
    titles,
    zoomSteps,
    requestClose: () => (closeHandler ? closeHandler() : Promise.resolve(true)),
    ...over,
  }
}
