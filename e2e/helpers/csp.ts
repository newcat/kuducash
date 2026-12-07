import type { Page } from '@playwright/test'

/** Collects CSP violations from the page's events and console (NFR-SECURITY-AC16). */
export function collectCspViolations(page: Page): () => string[] {
  const found: string[] = []
  void page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => {
      console.error(`Content Security Policy violation: ${e.violatedDirective} ${e.blockedURI}`)
    })
  })
  page.on('console', (m) => {
    if (/Content Security Policy/.test(m.text())) found.push(m.text())
  })
  return () => [...found]
}
