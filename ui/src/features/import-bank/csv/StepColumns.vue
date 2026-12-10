<script setup lang="ts">
import { CircleAlert } from '@lucide/vue'
import { computed, ref, toRef, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CsvColumnsDto, CsvLayoutDto, CsvRoleDto } from '@/api/generated/types'
import { localToday } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import { debounce } from '@/lib/debounce'
import CsvPreviewTable from './CsvPreviewTable.vue'
import CsvResultTable from './CsvResultTable.vue'
import CsvSettingsBar from './CsvSettingsBar.vue'
import { withRole } from './layout'
import { useCsvPreview } from './queries'

/**
 * The Columns step (FEAT-IMPORT-CSV 3): the file settings, a preview of the file with a role
 * picker per column, and the first lines as the review will read them. Every change asks the
 * core for a new preview; the core also says what is still missing, so the UI decides
 * nothing about the layout.
 */
const props = defineProps<{
  source: string
  initial: CsvColumnsDto
  accountName: string
}>()
const emit = defineEmits<{ continue: [layout: CsvLayoutDto]; back: [] }>()
const { t } = useI18n()

/** What the user sees and edits. */
const layout = ref<CsvLayoutDto>(props.initial.layout)
/** What the preview was asked for: typed values wait for a pause (NFR-PERFORMANCE 3.4). */
const asked = ref<CsvLayoutDto>(props.initial.layout)
const settle = debounce(() => {
  asked.value = layout.value
}, 200)

function change(next: CsvLayoutDto, typing: boolean): void {
  layout.value = next
  if (typing) {
    settle()
    return
  }
  settle.cancel()
  asked.value = next
}

const query = useCsvPreview(toRef(props, 'source'), asked, localToday(), props.initial)
const preview = computed(() => query.data.value ?? props.initial.preview)
/** The preview on screen is for an older layout than the one the user has now. */
const stale = computed(
  () => query.isPlaceholderData.value || asked.value !== layout.value || query.isError.value,
)

const dateChanged = computed(() => layout.value.date_format !== props.initial.layout.date_format)
const showDateHint = computed(() => props.initial.date_ambiguous && !dateChanged.value)

const emptyFile = computed(() => preview.value.total === 0)
const waiting = computed(() => {
  if (emptyFile.value) return t('import_bank.csv.no_lines')
  switch (preview.value.missing) {
    case 'date':
      return t('import_bank.csv.missing_date')
    case 'amount':
      return t('import_bank.csv.missing_amount')
    default:
      return null
  }
})
const canContinue = computed(() => waiting.value === null && !stale.value)
const waitingId = useId()

const results = computed(() => preview.value.results)
function pick(column: number, role: CsvRoleDto): void {
  change(withRole(layout.value, column, role), false)
}
</script>

<template>
  <section class="step-columns" :aria-label="t('import_bank.csv.title')">
    <OInlineMessage v-if="initial.looks_different" tone="info">
      {{ t('import_bank.csv.looks_different', { account: accountName }) }}
    </OInlineMessage>
    <CsvSettingsBar :layout="layout" @change="change" />
    <p v-if="showDateHint" class="step-columns__hint" role="status">
      <OIcon :icon="CircleAlert" />{{ t('import_bank.csv.date_hint') }}
    </p>
    <p v-if="preview.problems > 0" class="step-columns__hint" role="status">
      <OIcon :icon="CircleAlert" />{{
        t('import_bank.csv.problems', {
          n: String(preview.problems),
          total: String(preview.total),
        })
      }}
    </p>
    <p v-if="query.isError.value" class="step-columns__hint" role="alert">
      <OIcon :icon="CircleAlert" />{{ t('import_bank.csv.preview_failed') }}
    </p>
    <template v-if="!emptyFile">
      <CsvPreviewTable
        :columns="preview.columns"
        :rows="preview.rows"
        :roles="layout.roles"
        @role="pick"
      />
      <CsvResultTable :rows="results" />
    </template>
    <p v-else class="step-columns__empty">{{ t('import_bank.csv.no_lines') }}</p>
    <footer class="step-columns__footer">
      <p v-if="waiting !== null && !emptyFile" :id="waitingId" class="step-columns__waiting">
        {{ waiting }}
      </p>
      <OButton variant="secondary" @click="emit('back')">{{ t('import_bank.csv.back') }}</OButton>
      <OButton
        variant="primary"
        :disabled="!canContinue"
        :aria-describedby="waiting !== null && !emptyFile ? waitingId : undefined"
        @click="emit('continue', layout)"
        >{{ t('import_bank.csv.continue') }}</OButton
      >
    </footer>
  </section>
</template>

<style scoped>
.step-columns {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
  min-inline-size: 0;
}
.step-columns__hint {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  margin: 0;
}
.step-columns__empty {
  margin: 0;
}
.step-columns__footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
.step-columns__waiting {
  margin: 0;
  margin-inline-end: auto;
  color: var(--o-color-text-muted);
}
</style>
