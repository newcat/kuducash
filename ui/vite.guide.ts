import { readFileSync } from 'node:fs'
import MarkdownIt from 'markdown-it'
import type { Plugin } from 'vite'

const SUFFIX = '?guide'
const DEMOTED: Record<string, string> = { h1: 'h2', h2: 'h3', h3: 'h4', h4: 'h5', h5: 'h6' }

/** `Prices in another currency` → `prices-in-another-currency`, the guide's anchor ids. */
export function slug(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .trim()
    .replace(/\s+/gu, '-')
}

/**
 * The guide as `{ html, source }`. Raw HTML in the file is escaped (`html: false`), headings
 * get slug ids, and each heading drops one level because the view header owns the page's
 * only h1. Built at build time; the guide is never fetched at run time.
 */
export function renderGuide(source: string): string {
  const md = new MarkdownIt({ html: false, linkify: false })
  const defaultOpen = md.renderer.rules.heading_open
  md.renderer.rules.heading_open = (tokens, i, options, env, self) => {
    const token = tokens[i]
    if (token) {
      token.tag = DEMOTED[token.tag] ?? 'h6'
      const text = tokens[i + 1]?.content ?? ''
      token.attrSet('id', slug(text))
    }
    return defaultOpen
      ? defaultOpen(tokens, i, options, env, self)
      : self.renderToken(tokens, i, options)
  }
  const defaultClose = md.renderer.rules.heading_close
  md.renderer.rules.heading_close = (tokens, i, options, env, self) => {
    const token = tokens[i]
    if (token) token.tag = DEMOTED[token.tag] ?? 'h6'
    return defaultClose
      ? defaultClose(tokens, i, options, env, self)
      : self.renderToken(tokens, i, options)
  }
  const defaultLink = md.renderer.rules.link_open
  md.renderer.rules.link_open = (tokens, i, options, env, self) => {
    const token = tokens[i]
    const href = String(token?.attrGet('href') ?? '')
    if (token && /^https?:/u.test(href)) token.attrSet('rel', 'noopener noreferrer')
    return defaultLink
      ? defaultLink(tokens, i, options, env, self)
      : self.renderToken(tokens, i, options)
  }
  return md.render(source)
}

/** Resolves `file.md?guide` to `export default { html, source }`. */
export function guidePlugin(): Plugin {
  return {
    name: 'kuducash-guide',
    enforce: 'pre',
    async resolveId(id, importer) {
      if (!id.endsWith(SUFFIX)) return null
      const resolved = await this.resolve(id.slice(0, -SUFFIX.length), importer, { skipSelf: true })
      return resolved ? resolved.id + SUFFIX : null
    },
    load(id) {
      if (!id.endsWith(SUFFIX)) return null
      const file = id.slice(0, -SUFFIX.length)
      this.addWatchFile(file)
      const source = readFileSync(file, 'utf8')
      return `export default ${JSON.stringify({ html: renderGuide(source), source })}`
    },
  }
}
