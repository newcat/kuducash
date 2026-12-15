// The KuduCash version from the workspace Cargo.toml, so the UI reports the same version as the
// core (e.g. in "Copy details" on the migration screen, FEAT-BOOK-CREATE 5.3).
import { readFileSync } from 'node:fs'

export function kuducashVersion() {
  const toml = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8')
  const section = toml.split('[workspace.package]')[1] ?? ''
  return /^version\s*=\s*"([^"]+)"/m.exec(section)?.[1] ?? 'unknown'
}
