import type { Router } from 'vue-router'
import { defineCommand, type Command } from '@/commands/registry'
import { msg } from '@/i18n/msg'
import { lastReportPeriod } from './state'
import { periodQuery, type ReportId } from './url'

/** What the Reports commands need from the shell. */
export interface ReportCommandDeps {
  router: Router
  /** The open book, or null. */
  bookId: () => string | null
}

/**
 * Show net worth, Show income and spending, …: open that report with the period viewed last in
 * this book (FEAT-REPORTS-BASIC, UX notes: Commands).
 */
export function reportCommands(d: ReportCommandDeps): Command[] {
  const open = () => d.bookId() !== null
  const to = (id: string, label: Command['label'], report: ReportId) =>
    defineCommand({
      id,
      label,
      context: 'open',
      group: 'global',
      available: open,
      run: () => {
        const book = d.bookId()
        if (book === null) return
        // The last route's period carries over; the report's own filters start fresh.
        void d.router.push({
          path: `/reports/${report}`,
          query: periodQuery(lastReportPeriod(book)),
        })
      },
    })
  return [
    to('reports.netWorth', msg('command.reports.net_worth'), 'net-worth'),
    to(
      'reports.incomeAndSpending',
      msg('command.reports.income_and_spending'),
      'income-and-spending',
    ),
    to(
      'reports.whereTheMoneyGoes',
      msg('command.reports.where_the_money_goes'),
      'where-the-money-goes',
    ),
    to('reports.spendingOverTime', msg('command.reports.spending_over_time'), 'spending-over-time'),
  ]
}

/** What the Reports view's command does. */
export interface ReportsViewOps {
  view: () => 'chart' | 'table'
  toggle: () => void
}

/** `reports.toggleTable` (context Reports): Show as table, or Show as chart. */
export function reportsViewCommands(ops: ReportsViewOps): Command[] {
  return [
    defineCommand({
      id: 'reports.toggleTable',
      get label() {
        return ops.view() === 'chart'
          ? msg('command.reports.show_table')
          : msg('command.reports.show_chart')
      },
      context: 'view:reports',
      group: 'view',
      available: () => true,
      run: ops.toggle,
    }),
  ]
}
