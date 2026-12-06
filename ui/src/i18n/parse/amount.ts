import Decimal from 'decimal.js'
import type { DecimalText } from '@/api/generated/types'
import type { CommodityView } from '../format/commodity'
import { parseNumber } from './number'
import { separatorsFor } from './separators'

export type AmountParse =
  | { ok: true; value: DecimalText; rounded: boolean; expression: boolean }
  | { ok: false; error: 'invalid' | 'too_many_decimals' | 'division_by_zero' | 'too_large' }

/** Exact arithmetic for expressions (NFR-I18N 4.8; DOM-MONEY rule 10). */
const D = Decimal.clone({ precision: 40, rounding: Decimal.ROUND_HALF_EVEN })
const MAX_DIGITS = 28

const MINUS = ['-', '−']
const OPERATORS = ['+', '*', '/', '(', ')', '×', '÷', ...MINUS]

/** The commodity's own markers: code, symbol and narrow symbol, or the security symbol. */
function defaultMarkers(locale: string, c: CommodityView): string[] {
  if (c.kind === 'security') return [`${c.namespace}:${c.symbol}`, c.symbol]
  const symbol = (display: 'symbol' | 'narrowSymbol') =>
    new Intl.NumberFormat(locale, { style: 'currency', currency: c.code, currencyDisplay: display })
      .formatToParts(0)
      .find((p) => p.type === 'currency')?.value ?? c.code
  return [c.code, symbol('symbol'), symbol('narrowSymbol')]
}

/** Removes markers at either end of the text, after a leading sign too (4.1). */
function stripMarkers(text: string, markers: readonly string[]): string {
  const sorted = [...markers].filter((m) => m !== '').sort((a, b) => b.length - a.length)
  let s = text.trim()
  for (const m of sorted) {
    if (s.endsWith(m)) {
      s = s.slice(0, -m.length).trim()
      break
    }
  }
  const signMatch = /^[+\-−]?\s*/.exec(s)
  const sign = signMatch?.[0].trim() ?? ''
  const rest = s.slice(signMatch?.[0].length ?? 0)
  for (const m of sorted) {
    if (rest.startsWith(m)) return sign + rest.slice(m.length).trim()
  }
  return s
}

type Token = { kind: 'num'; text: string } | { kind: 'op'; op: string }

function tokenize(text: string): Token[] {
  const tokens: Token[] = []
  let num = ''
  const flush = () => {
    // Spaces between operators carry nothing.
    if (num.trim() !== '') tokens.push({ kind: 'num', text: num.trim() })
    num = ''
  }
  for (const ch of text) {
    if (OPERATORS.includes(ch)) {
      flush()
      tokens.push({
        kind: 'op',
        op: MINUS.includes(ch) ? '-' : ch === '×' ? '*' : ch === '÷' ? '/' : ch,
      })
    } else num += ch
  }
  flush()
  return tokens
}

class Invalid extends Error {}
class DivisionByZero extends Error {}

/** expr := term (('+'|'-') term)*; term := unary (('*'|'/') unary)*; unary := ('+'|'-') unary | primary */
function evaluate(
  tokens: Token[],
  operand: (text: string) => Decimal,
): { value: Decimal; binary: number } {
  let i = 0
  let binary = 0
  const peek = () => tokens[i]
  const isOp = (op: string) => {
    const t = peek()
    return t?.kind === 'op' && t.op === op
  }
  const expr = (): Decimal => {
    let v = term()
    while (isOp('+') || isOp('-')) {
      const op = (tokens[i++] as { op: string }).op
      binary++
      const r = term()
      v = op === '+' ? v.plus(r) : v.minus(r)
    }
    return v
  }
  const term = (): Decimal => {
    let v = unary()
    while (isOp('*') || isOp('/')) {
      const op = (tokens[i++] as { op: string }).op
      binary++
      const r = unary()
      if (op === '/' && r.isZero()) throw new DivisionByZero()
      v = op === '*' ? v.times(r) : v.div(r)
    }
    return v
  }
  const unary = (): Decimal => {
    if (isOp('-')) {
      i++
      return unary().neg()
    }
    if (isOp('+')) {
      i++
      return unary()
    }
    return primary()
  }
  const primary = (): Decimal => {
    const t = peek()
    if (t?.kind === 'num') {
      i++
      return operand(t.text)
    }
    if (isOp('(')) {
      i++
      const v = expr()
      if (!isOp(')')) throw new Invalid()
      i++
      return v
    }
    throw new Invalid()
  }
  const value = expr()
  if (i !== tokens.length) throw new Invalid()
  return { value, binary }
}

function canonical(v: Decimal, scale: number): DecimalText {
  return (v.isZero() ? v.abs() : v).toFixed(scale)
}

const tooLarge = (v: Decimal) => v.isFinite() && v.sd(true) > MAX_DIGITS

/** Parses an amount typed or pasted by the user (NFR-I18N 4.1–4.10). */
export function parseAmount(
  text: string,
  locale: string,
  commodity: CommodityView,
  markers?: readonly string[],
): AmountParse {
  const seps = separatorsFor(locale)
  const s = stripMarkers(text, markers ?? defaultMarkers(locale, commodity))
  if (s === '') return { ok: false, error: 'invalid' }
  const tokens = tokenize(s)
  const operand = (t: string) => {
    const n = parseNumber(t, seps)
    if (!n.ok) throw new Invalid()
    return new D(n.digits)
  }
  let result: { value: Decimal; binary: number }
  try {
    result = evaluate(tokens, operand)
  } catch (e) {
    if (e instanceof DivisionByZero) return { ok: false, error: 'division_by_zero' }
    return { ok: false, error: 'invalid' }
  }
  const scale = commodity.scale
  if (result.binary === 0) {
    // A single number: one leading sign at most, no parentheses (4.2).
    const signs = tokens.filter((t) => t.kind === 'op')
    const leadingSign = signs.length === 1 && tokens[0]?.kind === 'op' && tokens[0].op !== '('
    if (signs.length > 1 || (signs.length === 1 && !leadingSign))
      return { ok: false, error: 'invalid' }
    if (result.value.decimalPlaces() > scale) return { ok: false, error: 'too_many_decimals' }
    if (tooLarge(result.value)) return { ok: false, error: 'too_large' }
    return { ok: true, value: canonical(result.value, scale), rounded: false, expression: false }
  }
  const rounded = result.value.toDecimalPlaces(scale, Decimal.ROUND_HALF_EVEN)
  if (tooLarge(rounded)) return { ok: false, error: 'too_large' }
  return {
    ok: true,
    value: canonical(rounded, scale),
    rounded: !rounded.eq(result.value),
    expression: true,
  }
}
