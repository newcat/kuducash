import type { KuduCashError } from './errors'

/** An error as the user sees it: the message, and the technical details behind "Details". */
export interface PresentedError {
  message: string
  details: string
}

type Translate = (key: string, params?: Record<string, string>) => string

/** Maps an error code to its catalog message (UX-PRINCIPLES P8, NFR-I18N 7.5). */
export function presentError(
  e: KuduCashError,
  t: Translate,
  te: (key: string) => boolean,
): PresentedError {
  const key = `error.${e.code}`
  const message = te(key) ? t(key, { ...e.params }) : t('error.unknown')
  const params = Object.entries(e.params)
    .map(([k, v]) => `${k}=${v}`)
    .join(', ')
  const code = params ? `${e.code} (${params})` : e.code
  return { message, details: t('error.details', { code }) }
}
