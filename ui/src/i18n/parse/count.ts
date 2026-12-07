/**
 * A whole, non-negative count from the API, such as the seconds of `Retry-After`. Never
 * an amount: amounts stay decimal strings (ADR 0005). Anything else gives `fallback`.
 */
export function parseCount(text: string | undefined, fallback: number): number {
  return text !== undefined && /^\d{1,9}$/.test(text) ? parseInt(text, 10) : fallback
}
