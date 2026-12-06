#!/usr/bin/env node
// The style check of UX-DESIGN-SYSTEM §2.4 (AC3), part of `just check`. Component styles
// may use semantic tokens only: no literal colours, no literal lengths or durations
// except 0, 1px and 100%, and no primitive tokens.
// Usage: node scripts/check-styles.mjs [--root <ui folder>]
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import postcss from 'postcss'

const args = process.argv.slice(2)
const rootArg = args.indexOf('--root')
const root = rootArg >= 0 ? args[rootArg + 1] : fileURLToPath(new URL('..', import.meta.url))
const DIRS = ['src/design-system/components', 'src/features', 'src/shell', 'src/commands']

// CSS named colours (CSS Color 4), without transparent and currentcolor.
const NAMED = new Set(
  `aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue
darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange
darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise
darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia
gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred indigo
ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan
lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen lightskyblue
lightslategray lightslategrey lightsteelblue lightyellow lime limegreen linen magenta maroon
mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red
rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue slateblue
slategray slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet wheat white
whitesmoke yellow yellowgreen`.split(/\s+/),
)
const COLOR_FUNCTIONS = /(?<![\w-])(rgba?|hsla?|hwb|oklch|oklab|lab|lch|color)\(/i
const HEX = /#[0-9a-f]{3,8}(?![\w-])/i
const LENGTH = /(?<![\w-])(-?(?:\d+\.?\d*|\.\d+))(px|rem|em|ms|s|%|vh|vw|ch)(?![\w-])/gi
const ALLOWED = new Set(['1px', '100%'])

const primitivesFile = join(root, 'src/design-system/tokens/primitives.css')
const primitives = new Set()
if (existsSync(primitivesFile)) {
  postcss.parse(readFileSync(primitivesFile, 'utf8')).walkDecls((d) => {
    if (d.prop.startsWith('--')) primitives.add(d.prop)
  })
}

function vueFiles(dir) {
  if (!existsSync(dir)) return []
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return vueFiles(path)
    return name.endsWith('.vue') ? [path] : []
  })
}

function check(value) {
  const reasons = []
  const hex = HEX.exec(value)
  if (hex) reasons.push(`literal colour ${hex[0]}`)
  const fn = COLOR_FUNCTIONS.exec(value)
  if (fn) reasons.push(`literal colour ${fn[1]}()`)
  for (const ident of value.match(/(?<![\w-])-{0,2}[a-z][\w-]*/gi) ?? []) {
    if (NAMED.has(ident.toLowerCase())) reasons.push(`literal colour ${ident}`)
  }
  for (const m of value.matchAll(LENGTH)) {
    const zero = /^-?0*\.?0*$/.test(m[1])
    if (!zero && !ALLOWED.has(m[0].toLowerCase())) reasons.push(`literal length ${m[0]}`)
  }
  for (const m of value.matchAll(/var\(\s*(--[\w-]+)/g)) {
    if (primitives.has(m[1])) reasons.push(`primitive token ${m[1]}`)
  }
  return reasons
}

const failures = []
for (const file of DIRS.flatMap((d) => vueFiles(join(root, d)))) {
  const text = readFileSync(file, 'utf8')
  for (const m of text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)) {
    const offset = text.slice(0, m.index + m[0].indexOf('>') + 1).split('\n').length - 1
    postcss.parse(m[1]).walkDecls((d) => {
      // Custom properties declared in a component are values too.
      for (const reason of check(d.value)) {
        failures.push(
          `styles: ${relative(root, file)}:${offset + (d.source?.start?.line ?? 1)}: ${reason}`,
        )
      }
    })
  }
}

if (failures.length > 0) {
  console.error(failures.join('\n'))
  process.exit(1)
}
