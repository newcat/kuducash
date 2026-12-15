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
  ...COLORS.map((c) => `--k-color-${c}`),
  ...Array.from({ length: 8 }, (_, i) => `--k-color-chart-${String(i + 1)}`),
  '--k-font-sans',
  '--k-font-mono',
  '--k-font-numeric',
  ...TEXT_SIZES.flatMap((s) => [`--k-text-${s}`, `--k-text-${s}-lh`]),
  '--k-weight-regular',
  '--k-weight-semibold',
  '--k-measure',
  ...Array.from({ length: 10 }, (_, i) => `--k-space-${String(i)}`),
  '--k-radius-sm',
  '--k-radius-md',
  '--k-radius-lg',
  '--k-radius-full',
  '--k-shadow-popover',
  '--k-shadow-dialog',
  '--k-popup-max-inline-size',
  '--k-layer-sticky',
  '--k-layer-popover',
  '--k-layer-dialog',
  '--k-layer-toast',
  '--k-layer-tooltip',
  '--k-icon-sm',
  '--k-icon-md',
  '--k-control-height',
  '--k-row-height',
  '--k-cell-padding-x',
  '--k-control-padding-x',
  '--k-text-body',
  '--k-text-body-lh',
  '--k-gap-stack',
  '--k-duration-fast',
  '--k-duration-base',
  '--k-duration-slow',
  '--k-ease-standard',
  '--k-focus-ring-width',
  '--k-focus-ring-offset',
  '--k-focus-ring-offset-inset',
  '--k-focus-ring',
]

export interface ContrastPair {
  fg: string
  bg: string
  min: 4.5 | 3
}

const c = (name: string) => `--k-color-${name}`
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
