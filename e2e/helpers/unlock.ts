import type { Page } from '@playwright/test'

export const E2E_PASSPHRASE = 'e2e-passphrase-1'

/** Unlocks a book through the API (FEAT-UNLOCK's screen arrives in M6), then opens Overview. */
export async function unlock(page: Page, file = 'Household.ocash'): Promise<void> {
  await page.goto('/')
  const status = await page.evaluate(
    async ([file_name, passphrase]) => {
      const response = await fetch('/api/v1/unlock', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Ocash-Request': '1' },
        body: JSON.stringify({ file_name, key: { kind: 'passphrase', passphrase } }),
      })
      const body = (await response.json()) as { kind?: string }
      return body.kind ?? `http ${String(response.status)}`
    },
    [file, E2E_PASSPHRASE] as const,
  )
  if (status !== 'unlocked') throw new Error(`unlock failed: ${status}`)
  await page.goto('/overview')
  await page.getByRole('heading', { level: 1 }).waitFor()
}
