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
  }
}
