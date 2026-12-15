import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { runInThisContext } from 'node:vm'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { stubColorScheme } from '@/test/media'

const source = readFileSync(resolve(import.meta.dirname, '../../public/boot.js'), 'utf8')
// boot.js is a classic script: run it as one.
const runBoot = () => {
  runInThisContext(source)
}

describe('boot.js', () => {
  let media: ReturnType<typeof stubColorScheme>
  beforeEach(() => {
    localStorage.clear()
    delete document.documentElement.dataset.theme
    delete document.documentElement.dataset.density
  })
  afterEach(() => {
    media.restore()
  })

  it('UX-DESIGN-SYSTEM-AC4: dark OS + system preference → data-theme dark before the app mounts', () => {
    media = stubColorScheme(true)
    localStorage.setItem(
      'kuducash.prefs.v1',
      JSON.stringify({ theme: 'system', density: 'compact' }),
    )
    runBoot()
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.documentElement.dataset.density).toBe('compact')
  })

  it('an explicit theme wins over the OS', () => {
    media = stubColorScheme(true)
    localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ theme: 'light' }))
    runBoot()
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(document.documentElement.dataset.density).toBe('comfortable')
  })

  it('Review focus 5: invalid storage → defaults without throwing', () => {
    media = stubColorScheme(false)
    localStorage.setItem('kuducash.prefs.v1', '{broken')
    expect(runBoot).not.toThrow()
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(document.documentElement.dataset.density).toBe('comfortable')
    localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ theme: 'neon', density: 7 }))
    media.restore()
    media = stubColorScheme(true)
    runBoot()
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.documentElement.dataset.density).toBe('comfortable')
  })

  it('UX-DESIGN-SYSTEM-AC4: index.html runs boot.js as a blocking script in <head>, before the app', () => {
    const html = readFileSync(resolve(import.meta.dirname, '../../index.html'), 'utf8')
    const doc = new DOMParser().parseFromString(html, 'text/html')
    const boot = doc.head.querySelector('script[src="/boot.js"]')
    expect(boot).not.toBeNull()
    // Neither a module nor async/defer: it runs while the document parses, before first paint.
    for (const attr of ['type', 'async', 'defer']) expect(boot?.hasAttribute(attr)).toBe(false)
    const scripts = [...doc.querySelectorAll('script')]
    const app = scripts.findIndex((s) => s.getAttribute('type') === 'module')
    expect(scripts.indexOf(boot as HTMLScriptElement)).toBeLessThan(app)
  })
})
