// @vitest-environment node
import { readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import postcss, { type AtRule, type Rule } from 'postcss'
import { describe, expect, it } from 'vitest'
import { contrast } from './contrast'
import { CONTRAST_PAIRS, SEMANTIC_TOKENS } from './names'

const dir = fileURLToPath(new URL('.', import.meta.url))
const files = readdirSync(dir).filter((f) => f.endsWith('.css') && f !== 'index.css')

type Theme = 'light' | 'dark'
type Density = 'comfortable' | 'compact'
/** Declarations by selector, outside any @media block. */
const bySelector = new Map<string, Map<string, string>>()
const media = new Map<string, Map<string, string>>()

for (const f of files) {
  const root = postcss.parse(readFileSync(`${dir}/${f}`, 'utf8'))
  root.walkRules((rule: Rule) => {
    const parent = rule.parent
    const target = parent?.type === 'atrule' ? media : bySelector
    const prefix = parent?.type === 'atrule' ? `${(parent as AtRule).params}|` : ''
    for (const sel of rule.selectors) {
      const key = prefix + sel.replace(/"/g, "'")
      const decls = target.get(key) ?? new Map<string, string>()
      rule.walkDecls((d) => {
        decls.set(d.prop, d.value)
      })
      target.set(key, decls)
    }
  })
}

function resolve(
  name: string,
  { theme = 'light', density = 'comfortable' }: { theme?: Theme; density?: Density } = {},
): string | undefined {
  const scopes = [':root', `[data-theme='${theme}']`, `[data-density='${density}']`]
  let value: string | undefined
  for (const s of scopes) value = bySelector.get(s)?.get(name) ?? value
  if (value === undefined) return undefined
  return value.replace(
    /var\((--[\w-]+)\)/g,
    (_, ref: string) => resolve(ref, { theme, density }) ?? '?',
  )
}

const COLORS: Record<string, [string, string]> = {
  canvas: ['#F6F7F9', '#101318'],
  surface: ['#FFFFFF', '#161A20'],
  'surface-sunken': ['#EEF0F3', '#0C0F13'],
  'surface-raised': ['#FFFFFF', '#1E232B'],
  'surface-hover': ['#F1F3F6', '#1C2129'],
  'surface-selected': ['#E1EFF2', '#17343A'],
  'border-subtle': ['#E3E6EB', '#262C35'],
  border: ['#CDD2DA', '#343B46'],
  'border-strong': ['#7C8594', '#6E7786'],
  text: ['#1A1F27', '#E5E8ED'],
  'text-muted': ['#4C5563', '#B0B8C4'],
  'text-subtle': ['#5F6876', '#949DAA'],
  accent: ['#0E6A7B', '#5BB8C8'],
  'accent-hover': ['#0B5866', '#7CC8D5'],
  'on-accent': ['#FFFFFF', '#0A1A1E'],
  focus: ['#0E6A7B', '#5BB8C8'],
  danger: ['#B3261E', '#F28B82'],
  'danger-bg': ['#FCEBE9', '#3A1715'],
  warning: ['#8A5300', '#E8B04B'],
  'warning-bg': ['#FDF3DC', '#33260C'],
  success: ['#1D6E45', '#6CC895'],
  'success-bg': ['#E6F4EC', '#12301F'],
  'info-bg': ['#E1EFF2', '#17343A'],
  positive: ['#2A6B49', '#86C9A3'],
  scrim: ['rgb(16 19 24 / 40%)', 'rgb(0 0 0 / 60%)'],
  'chart-1': ['#1F6FB2', '#5AA9E6'],
  'chart-2': ['#C4520A', '#F08A4B'],
  'chart-3': ['#13836A', '#3FC1A0'],
  'chart-4': ['#8E4FA8', '#C08BDB'],
  'chart-5': ['#B0447A', '#E883B3'],
  'chart-6': ['#6B7A1F', '#B5C55A'],
  'chart-7': ['#4F5BBF', '#8E98EE'],
  'chart-8': ['#8A6200', '#E0B24A'],
}

describe('design tokens', () => {
  it('UX-DESIGN-SYSTEM-AC1: every semantic token is defined in every theme × density', () => {
    for (const theme of ['light', 'dark'] as const)
      for (const density of ['comfortable', 'compact'] as const)
        for (const name of SEMANTIC_TOKENS) {
          const v = resolve(name, { theme, density })
          expect(v, `${name} ${theme} ${density}`).toBeDefined()
          expect(v, `${name} ${theme} ${density}`).not.toContain('?')
        }
  })

  it('UX-DESIGN-SYSTEM-AC1: the colour values are the spec values', () => {
    for (const [token, [light, dark]] of Object.entries(COLORS)) {
      expect(resolve(`--o-color-${token}`, { theme: 'light' })?.toLowerCase(), token).toBe(
        light.toLowerCase(),
      )
      expect(resolve(`--o-color-${token}`, { theme: 'dark' })?.toLowerCase(), token).toBe(
        dark.toLowerCase(),
      )
    }
  })

  it('UX-DESIGN-SYSTEM-AC2: every contrast pair meets its threshold', () => {
    const failures: string[] = []
    for (const theme of ['light', 'dark'] as const)
      for (const { fg, bg, min } of CONTRAST_PAIRS) {
        const [a = '', b = ''] = [resolve(fg, { theme }), resolve(bg, { theme })]
        if (!/^#[0-9a-f]{6}$/i.test(a) || !/^#[0-9a-f]{6}$/i.test(b)) {
          failures.push(`${fg} on ${bg} ${theme}: not a hex colour`)
          continue
        }
        const ratio = contrast(a, b)
        if (ratio < min)
          failures.push(`${fg} on ${bg} ${theme}: ${ratio.toFixed(2)} < ${String(min)}`)
      }
    expect(failures).toEqual([])
  })

  it('UX-DESIGN-SYSTEM-AC5: density changes control and row height 36 → 28 px', () => {
    for (const t of ['--o-control-height', '--o-row-height']) {
      expect(resolve(t, { density: 'comfortable' })).toBe('2.25rem')
      expect(resolve(t, { density: 'compact' })).toBe('1.75rem')
    }
    expect(resolve('--o-text-body', { density: 'compact' })).toBe('0.8125rem')
  })

  it('reduced motion zeroes base and slow durations only', () => {
    const reduced = media.get('(prefers-reduced-motion: reduce)|:root')
    expect(reduced && Object.fromEntries(reduced)).toEqual({
      '--o-duration-base': '0ms',
      '--o-duration-slow': '0ms',
    })
    expect(resolve('--o-duration-fast')).toBe('100ms')
  })

  it('layers stack sticky < dialog < popover < toast < tooltip (§5.4)', () => {
    // A popover opened from inside a dialog (date picker, combobox) must sit above it.
    const layers = ['sticky', 'dialog', 'popover', 'toast', 'tooltip'].map((l) =>
      resolve(`--o-layer-${l}`),
    )
    expect(layers).toEqual(['10', '100', '200', '300', '400'])
  })

  it('sizes are in rem at the 16 px root (§2.5)', () => {
    expect(resolve('--o-text-md')).toBe('0.875rem')
    expect(resolve('--o-text-md-lh')).toBe('1.25rem')
    expect(resolve('--o-space-3')).toBe('0.5rem')
    expect(resolve('--o-space-9')).toBe('4rem')
  })
})
