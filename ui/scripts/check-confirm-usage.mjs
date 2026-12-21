#!/usr/bin/env node
// UX-DESIGN-SYSTEM-AC13: KConfirmDialog is only for the irreversible operations of
// UX-PRINCIPLES P5. A feature that needs it adds its file here, in review.
// Usage: node scripts/check-confirm-usage.mjs [--root <ui folder>]
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

export const ALLOWED_CONFIRM_USERS = [
  'src/shell/DiscardDraftsDialog.vue',
  // FEAT-BOOK-ENCRYPTION 5.3 and 8.1: changing the passphrase and removing protection (P5).
  'src/features/protection/ChangePassphraseDialog.vue',
  'src/features/protection/RemoveProtectionDialog.vue',
  // FEAT-HISTORY 7.3: shortening the history removes undo data for good (P5).
  'src/features/history/ShortenHistoryDialog.vue',
  // FEAT-PRICE-PROVIDERS 2.4: deleting a provider can't be undone (DOM-PRICE-PROVIDER 1.2, P5).
  'src/features/price-providers/DeleteProviderDialog.vue',
  // The dev-only gallery shows every component (UX-DESIGN-SYSTEM §12).
  'src/design-system/gallery/sections/Overlays.vue',
]

const args = process.argv.slice(2)
const rootArg = args.indexOf('--root')
const root = rootArg >= 0 ? args[rootArg + 1] : fileURLToPath(new URL('..', import.meta.url))
const SELF = [
  'src/design-system/components/KConfirmDialog.vue',
  'src/design-system/components/index.ts',
]

function files(dir) {
  if (!existsSync(dir)) return []
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return name === 'node_modules' ? [] : files(path)
    return /\.(ts|vue)$/.test(name) && !/\.test(-d)?\.ts$/.test(name) ? [path] : []
  })
}

const failures = []
for (const file of files(join(root, 'src'))) {
  const rel = relative(root, file).split('\\').join('/')
  if (SELF.includes(rel) || ALLOWED_CONFIRM_USERS.includes(rel)) continue
  if (/\bKConfirmDialog\b/.test(readFileSync(file, 'utf8'))) {
    failures.push(
      `confirm: ${rel}: KConfirmDialog is reserved for the operations in ALLOWED_CONFIRM_USERS`,
    )
  }
}
if (failures.length > 0) {
  console.error(failures.join('\n'))
  process.exit(1)
}
