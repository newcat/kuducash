<script setup lang="ts">
import { Check, Minus, X } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type {
  CategoryLabelDto,
  ComparisonDto,
  LineRowDto,
  MatchChoiceDto,
  MatchDetailsDto,
  MatchOptionDto,
  VerdictDto,
} from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { highlight, NONE } from './present'

/**
 * What a match is made of (FEAT-IMPORT-BANK 6.6): the existing transaction, each
 * criterion with its verdict and detail, the choices, and the other possible matches.
 */
const props = defineProps<{
  row: LineRowDto
  details: MatchDetailsDto
  commodity: CommodityView
  categoryName: (c: CategoryLabelDto) => string
}>()
const emit = defineEmits<{ choose: [choice: MatchChoiceDto, split: string | null] }>()
const { t } = useI18n()
const format = useFormat()

const money = (v: string) => formatMoney(v, props.commodity, format.value, { sign: 'always' })
const day = (d: string) => formatDate(d, format.value, 'medium')
const fileDay = computed(() => (props.row.date === null ? NONE : day(props.row.date)))

/** The existing transaction the line is matched with now. */
const shown = computed<MatchOptionDto | null>(
  () =>
    props.details.options.find((o) => o.comparison.split === props.details.chosen) ??
    props.details.options[0] ??
    null,
)
const others = computed(() => props.details.options.filter((o) => o !== shown.value))

const CRITERIA = ['amount', 'date', 'description', 'number'] as const
const VERDICT_ICON = { matches: Check, does_not_match: X, not_available: Minus } as const
const VERDICT_TEXT = {
  matches: 'import_bank.match.verdict.matches',
  does_not_match: 'import_bank.match.verdict.does_not_match',
  not_available: 'import_bank.match.verdict.not_available',
} as const

/** The plain detail line of a criterion; the description is rendered with its marks. */
function detail(
  criterion: (typeof CRITERIA)[number],
  verdict: VerdictDto,
  c: ComparisonDto,
  o: MatchOptionDto,
): string {
  switch (criterion) {
    case 'amount':
      return t('import_bank.match.detail.amount', {
        amount: props.row.amount === null ? NONE : money(props.row.amount),
      })
    case 'date':
      return c.days_apart === 0
        ? t('import_bank.match.detail.same_date', { date: fileDay.value })
        : t('import_bank.match.detail.days_apart', {
            n: String(Math.abs(c.days_apart)),
            file: fileDay.value,
            book: day(o.date),
          })
    case 'description':
      return ''
    case 'number':
      if (verdict === 'not_available') {
        return props.row.number === null
          ? t('import_bank.match.detail.no_number_file')
          : t('import_bank.match.detail.no_number_book')
      }
      return t('import_bank.match.detail.numbers', {
        file: props.row.number ?? '',
        book: o.number ?? '',
      })
  }
}

const choices = computed<{ id: MatchChoiceDto; key: string }[]>(() => {
  const all = [
    { id: 'keep_mine' as const, key: '1' },
    { id: 'use_bank' as const, key: '2' },
    { id: 'not_a_match' as const, key: '3' },
  ]
  // A reconciled split only keeps its own details (section 6.8).
  return props.row.reconciled_match ? all.filter((c) => c.id !== 'use_bank') : all
})
</script>

<template>
  <div class="match">
    <section v-if="shown" class="match__block" :aria-label="t('import_bank.match.existing')">
      <h3 class="match__heading">{{ t('import_bank.match.existing') }}</h3>
      <p class="match__line">
        {{ day(shown.date) }} · {{ shown.description }} · {{ categoryName(shown.category) }} ·
        {{ money(shown.amount) }}
      </p>
      <ul class="match__criteria">
        <li v-for="(criterion, i) in CRITERIA" :key="criterion" class="match__criterion">
          <span class="match__verdict">
            <OIcon :icon="VERDICT_ICON[shown.comparison.verdicts[i] ?? 'not_available']" />
            <span class="match__criterion-name">{{
              t(`import_bank.match.criterion.${criterion}`)
            }}</span>
            <span class="match__verdict-text">{{
              t(VERDICT_TEXT[shown.comparison.verdicts[i] ?? 'not_available'])
            }}</span>
          </span>
          <span v-if="criterion === 'description'" class="match__detail">
            '<template
              v-for="(p, k) in highlight(row.description, shown.comparison.shared?.in_file)"
              :key="k"
              ><mark v-if="p.marked">{{ p.text }}</mark
              ><template v-else>{{ p.text }}</template></template
            >' {{ t('import_bank.match.detail.in_file') }}, '<template
              v-for="(p, k) in highlight(shown.description, shown.comparison.shared?.in_book)"
              :key="k"
              ><mark v-if="p.marked">{{ p.text }}</mark
              ><template v-else>{{ p.text }}</template></template
            >' {{ t('import_bank.match.detail.in_book') }}
          </span>
          <span v-else class="match__detail">{{
            detail(
              criterion,
              shown.comparison.verdicts[i] ?? 'not_available',
              shown.comparison,
              shown,
            )
          }}</span>
        </li>
      </ul>
    </section>
    <div class="match__choices" role="group" :aria-label="t('import_bank.match.choices')">
      <OButton
        v-for="c in choices"
        :key="c.id"
        :variant="row.choice === c.id ? 'primary' : 'secondary'"
        :aria-pressed="row.choice === c.id"
        @click="emit('choose', c.id, null)"
      >
        {{ t(`import_bank.match.choice.${c.id}`) }}
      </OButton>
    </div>
    <section v-if="others.length > 0" class="match__block">
      <h3 class="match__heading">
        {{ t('import_bank.match.others', { n: String(others.length) }) }}
      </h3>
      <ul class="match__others">
        <li v-for="o in others" :key="o.comparison.split">
          <button
            type="button"
            class="match__other"
            @click="
              emit(
                'choose',
                row.choice === 'not_a_match' ? 'keep_mine' : (row.choice ?? 'keep_mine'),
                o.comparison.split,
              )
            "
          >
            {{ day(o.date) }} · {{ o.description }} · {{ categoryName(o.category) }} ·
            {{ money(o.amount) }} ·
            {{
              t('import_bank.match.score', {
                matching: String(o.comparison.score.matching),
                available: String(o.comparison.score.available),
              })
            }}
          </button>
        </li>
      </ul>
    </section>
  </div>
</template>

<style scoped>
.match {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.match__block {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.match__heading {
  margin: 0;
  font-size: var(--o-text-body);
  font-weight: var(--o-weight-semibold);
}
.match__line {
  margin: 0;
}
.match__criteria,
.match__others {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}
.match__criterion {
  display: flex;
  flex-direction: column;
}
.match__verdict {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-2);
}
.match__criterion-name {
  font-weight: var(--o-weight-semibold);
}
.match__verdict-text,
.match__detail {
  color: var(--o-color-text-muted);
}
.match__detail {
  margin-inline-start: var(--o-space-6);
}
.match__detail :deep(mark) {
  background: var(--o-color-surface-selected);
  color: inherit;
  font-weight: var(--o-weight-semibold);
}
.match__choices {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
.match__other {
  inline-size: 100%;
  padding: var(--o-space-2) var(--o-space-3);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
  text-align: start;
  cursor: pointer;
}
.match__other:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
</style>
