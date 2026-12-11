import { computed, defineComponent, h, type Component, type PropType } from 'vue'
import type { DateText, ReportPeriodDto, ReportSideDto, SignModeDto } from '@/api/generated/types'
import { useReport, type ReportOp, type RequestOf, type ResponseOf } from './queries'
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
 * THE SEAM for Tasks 13-16. Each report's body component replaces its placeholder here; the
 * view mounts `REPORT_BODIES[report]` below the period control with `ReportBodyProps`, and the
 * body runs its own query (`useReport`) and draws chart and table.
 */
function placeholder<Op extends ReportOp>(
  op: Op,
  request: (p: ReportBodyProps) => RequestOf<Op>,
  resolved: (r: ResponseOf<Op>) => { first: DateText; last: DateText } | null,
): Component {
  return defineComponent({
    props: {
      period: { type: Object as PropType<ReportPeriodDto>, required: true },
      today: { type: String, required: true },
      side: { type: String as PropType<ReportSideDto>, required: true },
      category: { type: String as PropType<string | null>, default: null },
      sign: { type: String as PropType<SignModeDto>, required: true },
    },
    setup(props) {
      const query = useReport(
        op,
        computed(() => request(props as ReportBodyProps)),
      )
      // Shows nothing yet. The resolved range is a seam for tests: they read which period's
      // response is on screen. The real bodies draw their own output instead.
      return () => {
        const range = query.data.value === undefined ? null : resolved(query.data.value)
        return h('span', {
          class: 'o-visually-hidden',
          'aria-hidden': 'true',
          'data-report-range': range === null ? '' : `${range.first}..${range.last}`,
        })
      }
    },
  })
}

const range = (r: { kind: string; report?: { period: { first: DateText; last: DateText } } }) =>
  r.kind === 'ready' && r.report ? r.report.period : null

export const REPORT_BODIES: Record<ReportId, Component> = {
  'net-worth': placeholder(
    'report_net_worth',
    (p) => ({ period: p.period, today: p.today, sign: p.sign }),
    range,
  ),
  'income-and-spending': placeholder(
    'report_income_and_spending',
    (p) => ({ period: p.period, today: p.today }),
    range,
  ),
  'where-the-money-goes': placeholder(
    'report_where_the_money_goes',
    (p) => ({ period: p.period, today: p.today, side: p.side, category: p.category }),
    range,
  ),
  'spending-over-time': placeholder(
    'report_spending_over_time',
    (p) => ({ period: p.period, today: p.today }),
    range,
  ),
}
