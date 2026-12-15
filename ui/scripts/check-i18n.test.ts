// @vitest-environment node
import { spawnSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const script = fileURLToPath(new URL('./check-i18n.mjs', import.meta.url))

interface Tree {
  code?: string
  en: object
  de: object
  keys?: { errors: string[]; history: string[]; strength: string[]; templates: string[] }
  terms?: { en: string[]; de: string[] }
  /** English phrases that contain a forbidden word but aren't the term, e.g. "credit card". */
  allowed?: string[]
  /** Keys whose message may use a forbidden word (the verb "Split", FEAT-REGISTER 5.2.6). */
  allowedKeys?: string[]
  deCaseSensitive?: boolean
}

function makeRoot(tree: Tree): string {
  const root = mkdtempSync(join(tmpdir(), 'kuducash-i18n-'))
  const write = (path: string, content: string) => {
    mkdirSync(dirname(join(root, path)), { recursive: true })
    writeFileSync(join(root, path), content)
  }
  write('src/a.ts', tree.code ?? '')
  write('src/i18n/locales/en.json', JSON.stringify(tree.en))
  write('src/i18n/locales/de.json', JSON.stringify(tree.de))
  const terms = tree.terms ?? { en: ['split'], de: ['Buchungszeile'] }
  write(
    'src/i18n/terms/en.json',
    JSON.stringify({
      forbidden: terms.en,
      allowed: tree.allowed ?? [],
      allowedKeys: tree.allowedKeys ?? [],
      labels: {},
    }),
  )
  write(
    'src/i18n/terms/de.json',
    JSON.stringify({
      caseSensitive: tree.deCaseSensitive ?? false,
      forbidden: terms.de,
      labels: {},
    }),
  )
  write(
    'src/api/generated/message-keys.json',
    JSON.stringify(tree.keys ?? { errors: [], history: [], strength: [], templates: [] }),
  )
  return root
}

function run(root?: string) {
  const args = root ? [script, '--root', root] : [script]
  const r = spawnSync(process.execPath, args, { encoding: 'utf8' })
  return { status: r.status, out: r.stdout + r.stderr }
}

describe('catalog check', () => {
  it('passes a consistent tree', () => {
    const r = run(
      makeRoot({ code: "t('a.b')", en: { a: { b: 'Hello' } }, de: { a: { b: 'Hallo' } } }),
    )
    expect(r.out).toBe('')
    expect(r.status).toBe(0)
  })

  it('NFR-I18N-AC13: a key used in code but missing in en fails and names the key', () => {
    const r = run(makeRoot({ code: "const x = t('shell.missing')", en: {}, de: {} }))
    expect(r.status).toBe(1)
    expect(r.out).toContain('shell.missing')
  })

  it('NFR-I18N-AC13: keys in msg(), $t() and keypath are found too', () => {
    const r = run(
      makeRoot({
        code: `msg('a.one'); $t("a.two"); <i18n-t keypath="a.three" />`,
        en: {},
        de: {},
      }),
    )
    expect(r.status).toBe(1)
    for (const k of ['a.one', 'a.two', 'a.three']) expect(r.out).toContain(k)
  })

  it('NFR-I18N-AC13: a German placeholder mismatch fails and names the key', () => {
    const r = run(makeRoot({ en: { x: '{count} items' }, de: { x: '{anzahl} Einträge' } }))
    expect(r.status).toBe(1)
    expect(r.out).toContain('placeholders: x')
  })

  it('placeholders are compared across plural branches', () => {
    const r = run(
      makeRoot({
        en: { x: 'one item | {count} items' },
        de: { x: 'ein Eintrag | {count} Einträge' },
      }),
    )
    expect(r.status).toBe(0)
  })

  it('a key missing in German fails for the shipped language and is listed', () => {
    const r = run(makeRoot({ en: { a: 'A', b: 'B' }, de: { a: 'A' } }))
    expect(r.status).toBe(1)
    expect(r.out).toContain('missing in de: b')
  })

  it('UX-PRINCIPLES-AC5: a plain-mode message with a forbidden term fails', () => {
    const bad = run(makeRoot({ en: { a: { b: 'Add a split' } }, de: { a: { b: 'Zeile' } } }))
    expect(bad.status).toBe(1)
    expect(bad.out).toContain('forbidden term: en a.b')
    const expert = run(
      makeRoot({
        en: { a: { b: { expert: 'Add a split' } } },
        de: { a: { b: { expert: 'Zeile' } } },
      }),
    )
    expect(expert.status).toBe(0)
    const german = run(makeRoot({ en: { a: 'Line' }, de: { a: 'Neue Buchungszeile' } }))
    expect(german.status).toBe(1)
    expect(german.out).toContain('forbidden term: de a')
  })

  it('German terms can match case-sensitively: the noun is forbidden, the verb is not', () => {
    const terms = { en: ['split'], de: ['Haben'] }
    const verb = run(
      makeRoot({ en: { a: 'x' }, de: { a: 'Sie haben es' }, terms, deCaseSensitive: true }),
    )
    expect(verb.status).toBe(0)
    const noun = run(
      makeRoot({ en: { a: 'x' }, de: { a: 'Soll und Haben' }, terms, deCaseSensitive: true }),
    )
    expect(noun.status).toBe(1)
  })

  it('an allowed phrase is not the forbidden term; the word alone still fails', () => {
    const terms = { en: ['credit'], de: ['Haben'] }
    const allowed = ['credit card']
    const card = run(makeRoot({ en: { a: 'Credit card' }, de: { a: 'x' }, terms, allowed }))
    expect(card.status).toBe(0)
    const alone = run(
      makeRoot({ en: { a: 'Credit card or credit' }, de: { a: 'x' }, terms, allowed }),
    )
    expect(alone.status).toBe(1)
    expect(alone.out).toContain('forbidden term: en a ("credit")')
  })

  it('a key listed in allowedKeys may use the word; other keys still fail', () => {
    const allowedKeys = ['a']
    const ok = run(makeRoot({ en: { a: 'Split' }, de: { a: 'x' }, allowedKeys }))
    expect(ok.status).toBe(0)
    const other = run(
      makeRoot({ en: { a: 'Split', b: 'Split' }, de: { a: 'x', b: 'x' }, allowedKeys }),
    )
    expect(other.status).toBe(1)
    expect(other.out).toContain('forbidden term: en b ("split")')
  })

  it('forbidden terms match whole words only', () => {
    const r = run(makeRoot({ en: { a: 'Splitting hairs' }, de: { a: 'x' } }))
    expect(r.status).toBe(0)
  })

  it('NFR-I18N-AC14: an error code without an English message fails', () => {
    const r = run(
      makeRoot({
        en: {},
        de: {},
        keys: { errors: ['x.y'], history: [], strength: [], templates: [] },
      }),
    )
    expect(r.status).toBe(1)
    expect(r.out).toContain('core key without message: error.x.y')
  })

  it('FEAT-BOOK-CREATE-AC9: a template category without an English name fails', () => {
    const r = run(
      makeRoot({
        en: {},
        de: {},
        keys: { errors: [], history: [], strength: [], templates: ['template.category.food'] },
      }),
    )
    expect(r.status).toBe(1)
    expect(r.out).toContain('core key without message: template.category.food')
  })

  it('the real catalogs pass', () => {
    const r = run()
    expect(r.out).toBe('')
    expect(r.status).toBe(0)
  })
})
