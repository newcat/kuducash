import type {
  AdjustmentDto,
  ImportReportDto,
  KindCountDto,
  ProblemDto,
} from '@/api/generated/types'
import { formatDate, formatTimestamp } from '@/i18n/format/date'
import {
  PROBLEM_KINDS,
  adjustmentKindLabel,
  adjustmentLine,
  formatCount,
  groupByKind,
  notImportedLine,
  problemKindLabel,
  problemLine,
  type PresentContext,
} from './present'

/**
 * The saved texts of section 13: the problem list of a blocked check (Save list…) and the
 * import report (Save report…, and the history entry's report). Plain UTF-8 text in the UI
 * language, with every item listed.
 */

function countsLines(r: ImportReportDto, c: PresentContext): string[] {
  const n = (v: number) => formatCount(v, c.format)
  const lines = [
    c.t('import.report.accounts', { n: n(r.counts.accounts) }),
    c.t('import.report.categories', { n: n(r.counts.categories) }),
    c.t('import.report.transactions', { n: n(r.counts.transactions) }),
    c.t('import.report.prices', { n: n(r.counts.prices) }),
    c.t('import.report.securities', { n: n(r.counts.securities) }),
  ]
  if (r.counts.first_date !== null && r.counts.last_date !== null) {
    lines.push(
      c.t('import.check.date_range', {
        from: formatDate(r.counts.first_date, c.format, 'medium'),
        to: formatDate(r.counts.last_date, c.format, 'medium'),
      }),
    )
  }
  return lines
}

function adjustmentSection(adjustments: readonly AdjustmentDto[], c: PresentContext): string[] {
  const out = [`${c.t('import.check.adjusted')} (${formatCount(adjustments.length, c.format)})`]
  if (adjustments.length === 0) out.push(c.t('import.report.none'))
  for (const g of groupByKind(adjustments)) {
    out.push('', `${adjustmentKindLabel(g.kind, c)} (${formatCount(g.items.length, c.format)})`)
    for (const a of g.items) out.push(`- ${adjustmentLine(a, c)}`)
  }
  return out
}

function notImportedSection(kinds: readonly KindCountDto[], c: PresentContext): string[] {
  const out = [c.t('import.check.not_imported')]
  if (kinds.length === 0) out.push(c.t('import.report.none'))
  for (const k of kinds) out.push(`- ${notImportedLine(k, c)}`)
  return out
}

/** The problem list of a blocked check, all problems grouped by kind. */
export function renderProblemList(
  fileName: string,
  problems: readonly ProblemDto[],
  c: PresentContext,
): string {
  const out = [
    c.t('import.report.problems_title', { file: fileName }),
    c.t('import.check.blocked'),
    c.t('import.check.fix_hint'),
  ]
  for (const g of groupByKind(problems, PROBLEM_KINDS)) {
    out.push('', `${problemKindLabel(g.kind, c)} (${formatCount(g.items.length, c.format)})`)
    for (const p of g.items) out.push(`- ${problemLine(p, c)}`)
  }
  return `${out.join('\n')}\n`
}

/** The import report (section 13.1). */
export function renderReport(r: ImportReportDto, c: PresentContext): string {
  const out = [
    c.t('import.report.title', { file: r.file_name }),
    c.t('import.report.format', { format: c.t(`import.format.${r.format}`) }),
  ]
  if (r.imported_at !== null) {
    out.push(c.t('import.report.imported_at', { at: formatTimestamp(r.imported_at, c.format) }))
  }
  out.push('', ...countsLines(r, c))
  if (r.balances_checked !== null) {
    out.push('', c.t('import.report.balances', { n: formatCount(r.balances_checked, c.format) }))
  }
  if (r.split_action_as_number) out.push('', c.t('import.report.split_action_as_number'))
  out.push('', ...adjustmentSection(r.adjustments, c))
  out.push('', ...notImportedSection(r.not_imported, c))
  return `${out.join('\n')}\n`
}
