import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

/** Builds the encrypted e2e book "Household" (crates/ocash-devtools, make-e2e-book). */
export default function globalSetup(): void {
  const root = fileURLToPath(new URL('..', import.meta.url))
  execFileSync(
    'cargo',
    ['run', '-q', '-p', 'ocash-devtools', '--bin', 'make-e2e-book', '--', 'e2e/.books/Household.ocash', '--passphrase', 'e2e-passphrase-1'],
    { cwd: root, stdio: 'inherit' },
  )
}
