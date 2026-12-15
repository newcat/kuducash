<script setup lang="ts">
import { CalendarDate, parseDate, type DateValue } from '@internationalized/date'
import { Calendar as CalendarIcon, ChevronLeft, ChevronRight } from '@lucide/vue'
import {
  CalendarCell,
  CalendarCellTrigger,
  CalendarGrid,
  CalendarGridBody,
  CalendarGridHead,
  CalendarGridRow,
  CalendarHeadCell,
  CalendarHeader,
  CalendarHeading,
  CalendarNext,
  CalendarPrev,
  CalendarRoot,
  DateFieldInput,
  DateFieldRoot,
  PopoverContent,
  PopoverPortal,
  PopoverRoot,
  PopoverTrigger,
} from 'reka-ui'
import { computed, inject, ref, shallowRef, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { expandYear, parseDateText } from '@/i18n/parse/date'
import { fieldKey } from './field'
import KFieldError from './KFieldError.vue'
import KIcon from './KIcon.vue'

const props = defineProps<{ modelValue: DateText | null; label: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: DateText | null] }>()
const { t } = useI18n()
const ctx = useFormat()
const field = inject(fieldKey, null)
const errorId = `date-${useId()}-error`

/** DOM-TRANSACTION rule 1. */
const MIN = new CalendarDate(1900, 1, 1)
const MAX = new CalendarDate(9999, 12, 31)
const currentYear = () => new Date().getFullYear()

const toCalendar = (v: DateText | null): DateValue | undefined => (v ? parseDate(v) : undefined)
// shallowRef: a deep ref would unwrap the CalendarDate class into a plain shape.
const value = shallowRef<DateValue | undefined>(toCalendar(props.modelValue))
const open = ref(false)
const error = ref<string | null>(null)

watch(
  () => props.modelValue,
  (v) => {
    if (v !== (value.value?.toString() ?? null)) value.value = toCalendar(v)
  },
)

/** ISO order uses en-CA's segments (YYYY-MM-DD). */
const locale = computed(() => (ctx.value.dateFormat === 'iso' ? 'en-CA' : ctx.value.formats))

/** Reka counts from Sunday = 0; the preference or the region decides (NFR-I18N 5.5). */
const weekStartsOn = computed((): 0 | 1 | 2 | 3 | 4 | 5 | 6 => {
  if (ctx.value.firstDay === 'monday') return 1
  if (ctx.value.firstDay === 'sunday') return 0
  const info = (
    new Intl.Locale(ctx.value.formats) as Intl.Locale & { getWeekInfo?: () => { firstDay: number } }
  ).getWeekInfo?.()
  return ((info?.firstDay ?? 1) % 7) as 0 | 1 | 2 | 3 | 4 | 5 | 6
})

const example = computed(() => formatDate('2026-11-28', ctx.value, 'short'))

function commit(next: DateValue | undefined) {
  value.value = next
  if (!next) {
    error.value = null
    emit('update:modelValue', null)
    return
  }
  // A two-digit year waits for the year segment's blur.
  if (next.year < 100) return
  if (next.compare(MIN) < 0 || next.compare(MAX) > 0) {
    error.value = t('parse.date.out_of_range')
    return
  }
  error.value = null
  emit('update:modelValue', next.toString())
}

/** NFR-I18N 5.4: two-digit years fall into the window around the current year. */
function onYearBlur() {
  const v = value.value
  if (v && v.year < 100) commit(v.set({ year: expandYear(v.year, currentYear()) }))
}

/** Pasted text: the locale's short format or ISO 8601 (NFR-I18N 5.4). */
function onPaste(e: ClipboardEvent) {
  const text = e.clipboardData?.getData('text') ?? ''
  e.preventDefault()
  const r = parseDateText(text, ctx.value.formats, ctx.value.dateFormat === 'iso', currentYear())
  if (!r.ok) {
    error.value =
      r.error === 'out_of_range'
        ? t('parse.date.out_of_range')
        : t('parse.date.invalid', { example: example.value })
    return
  }
  commit(parseDate(r.value))
}

function onKeydown(e: KeyboardEvent) {
  if (e.altKey && e.key === 'ArrowDown') {
    e.preventDefault()
    open.value = true
  }
}

const describedBy = computed(
  () =>
    [field?.describedBy.value, error.value ? errorId : null].filter(Boolean).join(' ') || undefined,
)
</script>

<template>
  <div class="k-date-input">
    <PopoverRoot v-model:open="open">
      <DateFieldRoot
        v-slot="{ segments }"
        v-bind="field ? { id: field.id } : {}"
        :model-value="value ?? null"
        :locale="locale"
        granularity="day"
        class="k-date-input__field"
        :class="{ 'k-date-input__field--invalid': error }"
        :aria-label="field ? undefined : label"
        :aria-describedby="describedBy"
        :aria-invalid="error ? 'true' : undefined"
        @update:model-value="commit"
        @keydown="onKeydown"
        @paste="onPaste"
      >
        <template v-for="item in segments" :key="item.part">
          <DateFieldInput
            v-if="item.part === 'literal'"
            :part="item.part"
            class="k-date-input__literal"
          >
            {{ item.value }}
          </DateFieldInput>
          <DateFieldInput
            v-else
            :part="item.part"
            class="k-date-input__segment"
            @blur="item.part === 'year' ? onYearBlur() : undefined"
          >
            {{ item.value }}
          </DateFieldInput>
        </template>
        <PopoverTrigger class="k-date-input__trigger" :aria-label="t('ds.date.open_calendar')">
          <KIcon :icon="CalendarIcon" />
        </PopoverTrigger>
      </DateFieldRoot>
      <PopoverPortal>
        <PopoverContent class="k-date-input__popover" :side-offset="4" align="end">
          <CalendarRoot
            v-slot="{ weekDays, grid }"
            v-bind="value ? { modelValue: value } : {}"
            :locale="ctx.language"
            :week-starts-on="weekStartsOn"
            :min-value="MIN"
            :max-value="MAX"
            fixed-weeks
            @update:model-value="
              (d: DateValue | undefined) => {
                commit(d)
                open = false
              }
            "
          >
            <CalendarHeader class="k-calendar__header">
              <CalendarPrev class="k-calendar__nav"><KIcon :icon="ChevronLeft" /></CalendarPrev>
              <CalendarHeading class="k-calendar__heading" />
              <CalendarNext class="k-calendar__nav"><KIcon :icon="ChevronRight" /></CalendarNext>
            </CalendarHeader>
            <CalendarGrid
              v-for="month in grid"
              :key="month.value.toString()"
              class="k-calendar__grid"
            >
              <CalendarGridHead>
                <CalendarGridRow>
                  <CalendarHeadCell v-for="day in weekDays" :key="day" class="k-calendar__head">
                    {{ day }}
                  </CalendarHeadCell>
                </CalendarGridRow>
              </CalendarGridHead>
              <CalendarGridBody>
                <CalendarGridRow v-for="(week, i) in month.rows" :key="i">
                  <CalendarCell v-for="d in week" :key="d.toString()" :date="d">
                    <CalendarCellTrigger :day="d" :month="month.value" class="k-calendar__day" />
                  </CalendarCell>
                </CalendarGridRow>
              </CalendarGridBody>
            </CalendarGrid>
          </CalendarRoot>
        </PopoverContent>
      </PopoverPortal>
    </PopoverRoot>
    <KFieldError v-if="error" :id="errorId">{{ error }}</KFieldError>
  </div>
</template>

<style>
.k-date-input {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
}
.k-date-input__field {
  display: inline-flex;
  align-items: center;
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
  font-variant-numeric: var(--k-font-numeric);
}
.k-date-input__field--invalid {
  border-color: var(--k-color-danger);
}
/* Each segment is a target of at least 24 × 24 px (WCAG 2.5.8, axe target-size). */
.k-date-input__segment {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-inline-size: var(--k-space-6);
  min-block-size: var(--k-space-6);
  padding-inline: var(--k-space-1);
  border-radius: var(--k-radius-sm);
}
.k-date-input__segment:focus {
  background: var(--k-color-surface-selected);
}
.k-date-input__segment[data-placeholder] {
  color: var(--k-color-text-subtle);
}
.k-date-input__literal {
  color: var(--k-color-text-muted);
}
.k-date-input__trigger {
  display: grid;
  place-items: center;
  margin-inline-start: auto;
  padding: var(--k-space-2);
  border: 0;
  border-radius: var(--k-radius-sm);
  background: transparent;
  color: var(--k-color-text-muted);
  cursor: pointer;
}
.k-date-input__popover {
  z-index: var(--k-layer-popover);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
}
.k-calendar__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-block-end: var(--k-space-3);
}
.k-calendar__heading {
  font-weight: var(--k-weight-semibold);
}
.k-calendar__nav,
.k-calendar__day {
  display: grid;
  place-items: center;
  inline-size: var(--k-control-height);
  block-size: var(--k-control-height);
  border: 0;
  border-radius: var(--k-radius-sm);
  background: transparent;
  color: var(--k-color-text);
  cursor: pointer;
}
.k-calendar__grid {
  border-collapse: collapse;
}
.k-calendar__head {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-xs);
  font-weight: var(--k-weight-regular);
}
.k-calendar__day[data-outside-view] {
  color: var(--k-color-text-subtle);
}
.k-calendar__day[data-selected] {
  background: var(--k-color-accent);
  color: var(--k-color-on-accent);
}
.k-calendar__day[data-today] {
  font-weight: var(--k-weight-semibold);
}
.k-calendar__day[data-highlighted],
.k-calendar__day:hover {
  background: var(--k-color-surface-hover);
}
</style>
