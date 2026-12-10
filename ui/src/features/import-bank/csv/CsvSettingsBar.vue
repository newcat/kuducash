<script setup lang="ts">
import { computed, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import type {
  CsvDateFormatDto,
  CsvEncodingDto,
  CsvLayoutDto,
  CsvSeparatorDto,
  DecimalSeparatorDto,
} from '@/api/generated/types'
import OCheckbox from '@/design-system/components/OCheckbox.vue'
import OField from '@/design-system/components/OField.vue'
import OSelect from '@/design-system/components/OSelect.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { parseCount } from '@/i18n/parse/count'
import { DATE_FORMATS } from './layout'

/**
 * The file settings of the Columns step (FEAT-IMPORT-CSV 3.1): how the file is split and
 * read. Reverse signs belongs to the Amount form, the two direction values to the Direction
 * form (3.3). Typed values report as `typing`, so the step can wait for a pause.
 */
const props = defineProps<{ layout: CsvLayoutDto }>()
const emit = defineEmits<{ change: [layout: CsvLayoutDto, typing: boolean] }>()
const { t } = useI18n()

const ENCODINGS: readonly CsvEncodingDto[] = [
  'utf8',
  'utf16le',
  'utf16be',
  'windows1252',
  'iso8859_1',
  'iso8859_15',
]
const SEPARATORS: readonly CsvSeparatorDto[] = ['comma', 'semicolon', 'tab', 'pipe']
const DECIMALS: readonly DecimalSeparatorDto[] = ['point', 'comma']
const MAX_SKIP = 50
const topId = useId()
const bottomId = useId()

const encodings = computed(() =>
  ENCODINGS.map((value) => ({ value, label: t(`import_bank.csv.encodings.${value}`) })),
)
const separators = computed(() =>
  SEPARATORS.map((value) => ({ value, label: t(`import_bank.csv.separators.${value}`) })),
)
const dateFormats = computed(() =>
  DATE_FORMATS.map((value) => ({ value, label: t(`import_bank.csv.date_formats.${value}`) })),
)
const decimals = computed(() =>
  DECIMALS.map((value) => ({ value, label: t(`import_bank.csv.decimals.${value}`) })),
)

const hasAmount = computed(() => props.layout.roles.includes('amount'))
const hasDirection = computed(() => props.layout.roles.includes('direction'))

function set(patch: Partial<CsvLayoutDto>, typing = false): void {
  emit('change', { ...props.layout, ...patch }, typing)
}

/** A count of lines to skip, kept within the core's limit. */
function skip(text: string): number {
  return Math.min(Math.max(parseCount(text, 0), 0), MAX_SKIP)
}
</script>

<template>
  <div class="csv-settings" role="group" :aria-label="t('import_bank.csv.settings')">
    <OField :label="t('import_bank.csv.encoding')">
      <OSelect
        :model-value="layout.encoding"
        :options="encodings"
        :label="t('import_bank.csv.encoding')"
        @update:model-value="(v) => set({ encoding: v })"
      />
    </OField>
    <OField :label="t('import_bank.csv.separator')">
      <OSelect
        :model-value="layout.separator"
        :options="separators"
        :label="t('import_bank.csv.separator')"
        @update:model-value="(v) => set({ separator: v })"
      />
    </OField>
    <OField :id="topId" :label="t('import_bank.csv.skip_top')">
      <input
        :id="topId"
        class="csv-settings__number"
        type="number"
        min="0"
        :max="MAX_SKIP"
        :value="layout.skip_top"
        @change="(e) => set({ skip_top: skip((e.target as HTMLInputElement).value) })"
      />
    </OField>
    <OField :id="bottomId" :label="t('import_bank.csv.skip_bottom')">
      <input
        :id="bottomId"
        class="csv-settings__number"
        type="number"
        min="0"
        :max="MAX_SKIP"
        :value="layout.skip_bottom"
        @change="(e) => set({ skip_bottom: skip((e.target as HTMLInputElement).value) })"
      />
    </OField>
    <OCheckbox
      :model-value="layout.header"
      :label="t('import_bank.csv.header')"
      @update:model-value="(v) => set({ header: v === true })"
    />
    <OField :label="t('import_bank.csv.date_format')">
      <OSelect
        :model-value="layout.date_format as CsvDateFormatDto"
        :options="dateFormats"
        :label="t('import_bank.csv.date_format')"
        @update:model-value="(v) => set({ date_format: v })"
      />
    </OField>
    <OField :label="t('import_bank.csv.decimal')">
      <OSelect
        :model-value="layout.decimal"
        :options="decimals"
        :label="t('import_bank.csv.decimal')"
        @update:model-value="(v) => set({ decimal: v })"
      />
    </OField>
    <OCheckbox
      v-if="hasAmount && !hasDirection"
      :model-value="layout.reverse_signs"
      :label="t('import_bank.csv.reverse_signs')"
      @update:model-value="(v) => set({ reverse_signs: v === true })"
    />
    <template v-if="hasDirection">
      <OField :label="t('import_bank.csv.value_in')" :hint="t('import_bank.csv.direction_hint')">
        <OTextInput
          :model-value="layout.direction_in"
          @update:model-value="(v) => set({ direction_in: v }, true)"
        />
      </OField>
      <OField :label="t('import_bank.csv.value_out')">
        <OTextInput
          :model-value="layout.direction_out"
          @update:model-value="(v) => set({ direction_out: v }, true)"
        />
      </OField>
    </template>
  </div>
</template>

<style scoped>
.csv-settings {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: var(--o-space-4);
}
.csv-settings__number {
  box-sizing: border-box;
  inline-size: calc(var(--o-space-9) * 1.5);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text);
  font: inherit;
}
</style>
