/** The semantic tokens of UX-DESIGN-SYSTEM; components use only these (§2.2). */

const COLORS = [
  'canvas',
  'surface',
  'surface-sunken',
  'surface-raised',
  'surface-hover',
  'surface-selected',
  'border-subtle',
  'border',
  'border-strong',
  'text',
  'text-muted',
  'text-subtle',
  'accent',
  'accent-hover',
  'on-accent',
  'focus',
  'danger',
  'danger-bg',
  'warning',
  'warning-bg',
  'success',
  'success-bg',
  'info-bg',
  'positive',
  'scrim',
] as const

const TEXT_SIZES = ['xs', 'sm', 'md', 'lg', 'xl', '2xl', 'display'] as const

export const SEMANTIC_TOKENS: readonly string[] = [
  ...COLORS.map((c) => `--o-color-${c}`),
  ...Array.from({ length: 8 }, (_, i) => `--o-color-chart-${String(i + 1)}`),
  '--o-font-sans',
  '--o-font-mono',
  '--o-font-numeric',
  ...TEXT_SIZES.flatMap((s) => [`--o-text-${s}`, `--o-text-${s}-lh`]),
  '--o-weight-regular',
  '--o-weight-semibold',
  '--o-measure',
  ...Array.from({ length: 10 }, (_, i) => `--o-space-${String(i)}`),
  '--o-radius-sm',
  '--o-radius-md',
  '--o-radius-lg',
  '--o-radius-full',
  '--o-shadow-popover',
  '--o-shadow-dialog',
  '--o-popup-max-inline-size',
  '--o-layer-sticky',
  '--o-layer-popover',
  '--o-layer-dialog',
  '--o-layer-toast',
  '--o-layer-tooltip',
  '--o-icon-sm',
  '--o-icon-md',
  '--o-control-height',
  '--o-row-height',
  '--o-cell-padding-x',
  '--o-control-padding-x',
  '--o-text-body',
  '--o-text-body-lh',
  '--o-gap-stack',
  '--o-duration-fast',
  '--o-duration-base',
  '--o-duration-slow',
  '--o-ease-standard',
  '--o-focus-ring-width',
  '--o-focus-ring-offset',
  '--o-focus-ring-offset-inset',
  '--o-focus-ring',
]

export interface ContrastPair {
  fg: string
  bg: string
  min: 4.5 | 3
}

const c = (name: string) => `--o-color-${name}`
const pairs = (fgs: string[], bgs: string[], min: 4.5 | 3): ContrastPair[] =>
  fgs.flatMap((fg) => bgs.map((bg) => ({ fg: c(fg), bg: c(bg), min })))

const SURFACES = [
  'canvas',
  'surface',
  'surface-sunken',
  'surface-raised',
  'surface-hover',
  'surface-selected',
]
const CHARTS = Array.from({ length: 8 }, (_, i) => `chart-${String(i + 1)}`)

/** The pairs of UX-DESIGN-SYSTEM §3.2 rules 1–4. */
export const CONTRAST_PAIRS: readonly ContrastPair[] = [
  // Rule 1
  ...pairs(
    ['text', 'text-muted', 'text-subtle', 'accent', 'danger', 'warning', 'success', 'positive'],
    SURFACES,
    4.5,
  ),
  // Rule 2
  ...pairs(['danger'], ['danger-bg'], 4.5),
  ...pairs(['warning'], ['warning-bg'], 4.5),
  ...pairs(['success'], ['success-bg'], 4.5),
  ...pairs(['text'], ['danger-bg', 'warning-bg', 'success-bg', 'info-bg'], 4.5),
  // Rule 3
  ...pairs(['on-accent'], ['accent', 'accent-hover'], 4.5),
  // Rule 4
  ...pairs(['border-strong', 'focus', ...CHARTS], ['canvas', 'surface', 'surface-sunken'], 3),
  ...pairs(['border-strong', 'focus'], ['surface-raised', 'surface-hover'], 3),
]
