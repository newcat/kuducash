// @vitest-environment node
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const script = fileURLToPath(new URL('./check-bundle.mjs', import.meta.url))
const run = (dist: string) =>
  spawnSync(process.execPath, [script, '--dist', dist], { encoding: 'utf8' })

function dist(files: Record<string, string>): string {
  const dir = mkdtempSync(join(tmpdir(), 'kuducash-dist-'))
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(join(dir, name, '..'), { recursive: true })
    writeFileSync(join(dir, name), content)
  }
  return dir
}

describe('bundle check', () => {
  it('UX-DESIGN-SYSTEM-AC17: a gallery chunk or marker fails the check', () => {
    expect(run(dist({ 'assets/GalleryView-x.js': '' })).status).toBe(1)
    const marker = run(dist({ 'assets/index.js': '<main data-gallery-root>' }))
    expect(marker.status).toBe(1)
    expect(marker.stderr).toContain('data-gallery-root')
    expect(run(dist({ 'assets/index.js': 'ok', 'index.html': '<div id="app">' })).status).toBe(0)
  })
})
