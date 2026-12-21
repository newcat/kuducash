// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { renderGuide, slug } from '../vite.guide'

describe('guide plugin', () => {
  it('FEAT-PRICE-PROVIDERS-AC20: headings get slug ids and drop one level', () => {
    expect(slug('Prices in another currency')).toBe('prices-in-another-currency')
    const html = renderGuide('# Top\n\n## Prices in another currency\n')
    expect(html).toContain('<h2 id="top">Top</h2>')
    expect(html).toContain('<h3 id="prices-in-another-currency">')
  })

  it('FEAT-PRICE-PROVIDERS-AC20: raw HTML in the source is escaped', () => {
    const html = renderGuide('<script>alert(1)</script>\n')
    expect(html).not.toContain('<script>')
    expect(html).toContain('&lt;script&gt;')
  })
})
