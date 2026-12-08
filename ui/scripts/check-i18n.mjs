#!/usr/bin/env node
// The catalog check of NFR-I18N 7.7, part of `just check`:
// - every key used in code exists in English (AC13);
// - every shipped language has exactly the English keys;
// - placeholders match between languages, across plural branches (AC13);
// - every message key the core can send has an English message (AC14);
// - plain-mode messages contain no forbidden term of their language (UX-PRINCIPLES-AC5).
// Usage: node scripts/check-i18n.mjs [--root <ui folder>]
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const args = process.argv.slice(2)
const rootArg = args.indexOf('--root')
const root = rootArg >= 0 ? args[rootArg + 1] : fileURLToPath(new URL('..', import.meta.url))
const LANGS = ['en', 'de']
const failures = []
const fail = (rule, key) => failures.push(`i18n: ${rule}: ${key}`)

const readJson = (path) => JSON.parse(readFileSync(join(root, path), 'utf8'))

function flatten(obj, prefix = '', out = new Map()) {
  for (const [k, v] of Object.entries(obj)) {
    const key = prefix ? `${prefix}.${k}` : k
    if (typeof v === 'string') out.set(key, v)
    else if (v && typeof v === 'object') flatten(v, key, out)
  }
  return out
}

function files(dir) {
  const out = []
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) {
      if (name === 'generated' || name === 'lint-fixtures' || name === 'node_modules') continue
      out.push(...files(path))
    } else if (/\.(ts|vue)$/.test(name) && !/\.(test|perf)\.ts$|\.test-d\.ts$/.test(name)) {
      out.push(path)
    }
  }
  return out
}

const placeholders = (message) =>
  [...new Set([...message.matchAll(/\{\s*([\w]+)\s*\}/g)].map((m) => m[1]))].sort().join(',')

const catalogs = Object.fromEntries(
  LANGS.map((l) => [l, flatten(readJson(`src/i18n/locales/${l}.json`))]),
)
const en = catalogs.en

// 1. Keys used in code.
const used = new Map()
const patterns = [
  /(?:^|[^\w$])(?:\$t|t|te|tc|msg)\(\s*(['"`])([A-Za-z0-9_.]+)\1/g,
  /keypath="([A-Za-z0-9_.]+)"/g,
]
for (const file of files(join(root, 'src'))) {
  const text = readFileSync(file, 'utf8')
  for (const re of patterns) {
    for (const m of text.matchAll(re)) {
      const key = m[2] ?? m[1]
      if (!used.has(key)) used.set(key, relative(root, file))
    }
  }
}
for (const [key, file] of used) {
  if (!en.has(key)) fail('missing in en', `${key} (${file})`)
}

// 2. Every shipped language has every key, and no others; 3. placeholders match.
for (const lang of LANGS.filter((l) => l !== 'en')) {
  const cat = catalogs[lang]
  for (const [key, message] of en) {
    if (!cat.has(key)) fail(`missing in ${lang}`, key)
    else if (placeholders(cat.get(key)) !== placeholders(message)) fail('placeholders', key)
  }
  for (const key of cat.keys()) if (!en.has(key)) fail(`unknown in ${lang}`, key)
}

// 4. The core's message keys.
const core = readJson('src/api/generated/message-keys.json')
for (const code of core.errors)
  if (!en.has(`error.${code}`)) fail('core key without message', `error.${code}`)
for (const key of [...core.history, ...core.strength, ...core.templates])
  if (!en.has(key)) fail('core key without message', key)

// 5. Forbidden terms in plain-mode messages.
for (const lang of LANGS) {
  // German nouns are capitalised, so its terms match case-sensitively: "Haben" (credit)
  // is forbidden, the verb "haben" isn't (NFR-I18N 7.6 lets translators refine the list).
  // `allowed` lists phrases that contain a forbidden word without being the accounting term,
  // such as the plain type "Credit card" of FEAT-ACCOUNTS 1.1; they're removed before matching.
  // `allowedKeys` lists keys whose message is spec copy using the word in another sense:
  // the verb "Split" of FEAT-REGISTER 5.2.6, where the noun "split" is still forbidden.
  const {
    forbidden,
    allowed = [],
    allowedKeys = [],
    caseSensitive = false,
  } = readJson(`src/i18n/terms/${lang}.json`)
  const allowedRes = allowed.map(
    (phrase) =>
      new RegExp(
        `(?<![\\p{L}\\p{N}])${phrase.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}])`,
        caseSensitive ? 'gu' : 'giu',
      ),
  )
  const res = forbidden.map((term) => ({
    term,
    re: new RegExp(
      `(?<![\\p{L}\\p{N}])${term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}])`,
      caseSensitive ? 'u' : 'iu',
    ),
  }))
  for (const [key, message] of catalogs[lang]) {
    if (key.split('.').at(-1) === 'expert' || allowedKeys.includes(key)) continue
    const rest = allowedRes.reduce((text, re) => text.replace(re, ' '), message)
    const hit = res.find(({ re }) => re.test(rest))
    if (hit) fail('forbidden term', `${lang} ${key} ("${hit.term}")`)
  }
}

if (failures.length > 0) {
  console.error(failures.join('\n'))
  process.exit(1)
}
