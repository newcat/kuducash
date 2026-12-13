import { Check, Lock } from '@lucide/vue'
import { computed, h, type Ref, type VNode } from 'vue'
import { useI18n } from 'vue-i18n'
import type { MoneyDto, SearchResultRowDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import OBadge from '@/design-system/components/OBadge.vue'
import ODate from '@/design-system/components/ODate.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { statusIcon } from '@/features/register/present'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { amountSpeech } from '@/i18n/format/speech'
import { usePrefsStore } from '@/stores/prefs'
import './cells.css'
import {
  notesPreview,
  otherSide,
  sideCell,
  sideNames,
  sideSpeech,
  type SearchColumn,
} from './present'
import ResultNotes from './ResultNotes.vue'
import ResultText from './ResultText.vue'

const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }

/**
 * Headers and cells of a search result table (FEAT-SEARCH 5), shared by Search and the Overview's
 * Recently added. `filtered` and `scope` describe the account filter, if any.
 */
export function useResultCells(o: { filtered: Ref<boolean>; scope: Ref<ReadonlySet<string>> }): {
  header: (c: SearchColumn) => string
  cell: (c: SearchColumn, r: SearchResultRowDto) => string | VNode
} {
  const { t } = useI18n()
  const tr = (key: string, params?: Record<string, unknown>) => t(key, params ?? {})
  const ctx = useFormat()
  const prefs = usePrefsStore()
  const accounts = useAllAccounts()
  const commodities = useAllCommodities()
  const expert = computed(() => prefs.prefs.expert)
  const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
  const views = computed(
    () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
  )
  const viewOf = (id: string): CommodityView => views.value.get(id) ?? UNKNOWN
  const names = (ids: readonly string[]) => sideNames(ids, byId.value, expert.value)

  function sideNode(list: readonly string[]): string | VNode {
    const cell = sideCell(names(list), tr)
    if (cell.list === null) return cell.text
    return h(OTooltip, { text: cell.list.join(', ') }, () =>
      h('span', [
        h('span', { 'aria-hidden': 'true' }, cell.text),
        h('span', { class: 'o-visually-hidden' }, sideSpeech(cell)),
      ]),
    )
  }

  function amountNode(m: MoneyDto, r: SearchResultRowDto, sign: 'never' | 'always'): VNode {
    const view = viewOf(m.commodity)
    if (r.voided) {
      return h('span', { class: 'search-view__amount' }, [
        h('s', { 'aria-hidden': 'true' }, formatMoney(m.amount, view, ctx.value, { sign })),
        h(
          'span',
          { class: 'o-visually-hidden' },
          t('register.voided_speech', { amount: amountSpeech(m.amount, view, ctx.value, tr) }),
        ),
      ])
    }
    const text = formatMoney(m.amount, view, ctx.value, { sign })
    return h('span', { class: 'search-view__amount' }, [
      h('span', { 'aria-hidden': 'true' }, text),
      h(
        'span',
        { class: 'o-visually-hidden' },
        amountSpeech(m.amount, view, ctx.value, tr, { sign }),
      ),
    ])
  }

  const header = (c: SearchColumn): string => {
    switch (c) {
      case 'date':
        return t('register.column.date')
      case 'description':
        return t('register.column.description')
      case 'from':
        return expert.value ? t('search.column.credit.expert') : t('search.column.from')
      case 'to':
        return expert.value ? t('search.column.debit.expert') : t('search.column.to')
      case 'other':
        return expert.value ? t('register.column.transfer.expert') : t('register.column.category')
      case 'status':
        return t(expert.value ? 'register.column.r.expert' : 'register.column.status')
      case 'amount':
        return t('search.column.amount')
    }
  }

  const cell = (c: SearchColumn, r: SearchResultRowDto): string | VNode => {
    switch (c) {
      case 'date':
        return h(ODate, { value: r.post_date })
      case 'description':
        return h('span', { class: 'search-view__description' }, [
          h('span', { class: 'search-view__line' }, [
            r.number === null ? null : `${r.number} `,
            h(ResultText, { segments: r.description }),
            r.voided ? h(OBadge, null, () => t('register.voided')) : null,
          ]),
          notesPreview(r.notes) === null
            ? null
            : h(ResultNotes, { segments: r.notes, class: 'search-view__note' }),
          r.matched_line === null
            ? null
            : h('span', { class: 'search-view__note' }, [
                h(ResultText, { segments: r.matched_line }),
              ]),
        ])
      case 'from':
        return sideNode(r.from)
      case 'to':
        return sideNode(r.to)
      case 'other':
        return sideNode(otherSide(r, o.scope.value))
      case 'status': {
        const s = r.status === null ? null : statusIcon(r.status)
        return s === null || s.icon === null
          ? ''
          : h(OIcon, { icon: s.icon === 'check' ? Check : Lock, label: t(s.label) })
      }
      case 'amount':
        return o.filtered.value
          ? h(
              'span',
              { class: 'search-view__amounts' },
              r.account_amounts.map((m) => amountNode(m, r, 'always')),
            )
          : amountNode(r.amount, r, 'never')
    }
  }

  return { header, cell }
}
