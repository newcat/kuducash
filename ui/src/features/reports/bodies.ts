import type { Component } from 'vue'
import type { DateText, ReportPeriodDto, ReportSideDto, SignModeDto } from '@/api/generated/types'
import IncomeSpendingReport from './IncomeSpendingReport.vue'
import NetWorthReport from './NetWorthReport.vue'
import SpendingOverTimeReport from './SpendingOverTimeReport.vue'
import WhereMoneyGoesReport from './WhereMoneyGoesReport.vue'
import type { ReportId } from './url'

/** What the view hands to every report body: the route's state and the device's `today`. */
export interface ReportBodyProps {
  period: ReportPeriodDto
  today: DateText
  side: ReportSideDto
  category: string | null
  sign: SignModeDto
}

/**
 * THE SEAM between the view and the reports: the view mounts `REPORT_BODIES[report]` below the
 * period control with `ReportBodyProps`, and the body runs its own query (`useReport`) and draws
 * chart and table.
 */
export const REPORT_BODIES: Record<ReportId, Component> = {
  'net-worth': NetWorthReport,
  'income-and-spending': IncomeSpendingReport,
  'where-the-money-goes': WhereMoneyGoesReport,
  'spending-over-time': SpendingOverTimeReport,
}
