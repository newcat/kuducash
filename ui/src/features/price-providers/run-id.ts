/**
 * A fresh id for one test or fetch run. The core remembers a cancelled id and refuses it
 * if it is reused, so every run takes a new one (FEAT-PRICE-PROVIDERS 7.4).
 */
export function newRunId(): string {
  return crypto.randomUUID()
}
