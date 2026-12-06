import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { detectMac, navigatorLocales, type Platform } from './platform'

const ZOOM_STEPS = [0.5, 0.67, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2]

export function createDesktopPlatform(): Platform {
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
      let unlisten: (() => void) | null = null
      let cancelled = false
      void getCurrentWindow()
        .onCloseRequested(async (event) => {
          event.preventDefault()
          if (await handler()) await getCurrentWindow().destroy()
        })
        .then((u) => {
          if (cancelled) u()
          else unlisten = u
        })
      return () => {
        cancelled = true
        unlisten?.()
      }
    },
    zoom(step) {
      if (step === 'reset') zoomIndex = ZOOM_STEPS.indexOf(1)
      else if (step === 'in') zoomIndex = Math.min(zoomIndex + 1, ZOOM_STEPS.length - 1)
      else zoomIndex = Math.max(zoomIndex - 1, 0)
      void getCurrentWebview().setZoom(ZOOM_STEPS[zoomIndex] ?? 1)
    },
  }
}
