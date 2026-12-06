#!/usr/bin/env node
// UX-DESIGN-SYSTEM-AC17: the production build contains no trace of the gallery.
// Usage: node scripts/check-bundle.mjs [--dist <folder>]
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const args = process.argv.slice(2)
const distArg = args.indexOf('--dist')
const dist = distArg >= 0 ? args[distArg + 1] : fileURLToPath(new URL('../dist', import.meta.url))
if (!existsSync(dist)) {
  console.error(`bundle: ${dist} doesn't exist; run the build first`)
  process.exit(1)
}

function files(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    return statSync(path).isDirectory() ? files(path) : [path]
  })
}

const failures = []
for (const file of files(dist)) {
  const rel = relative(dist, file)
  if (/gallery/i.test(rel)) failures.push(`bundle: ${rel}: a gallery file in the production build`)
  else if (
    /\.(js|html|css)$/.test(file) &&
    readFileSync(file, 'utf8').includes('data-gallery-root')
  ) {
    failures.push(`bundle: ${rel}: contains data-gallery-root`)
  }
}
if (failures.length > 0) {
  console.error(failures.join('\n'))
  process.exit(1)
}
