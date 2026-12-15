<script setup lang="ts">
import { computed, onMounted, useId, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ImportReportDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import { usePlatform } from '@/platform/platform'
import { useFailureReport } from '@/shell/session'
import { formatCount, type PresentContext } from './present'
import { renderReport } from './report'
import ReportLists from './ReportLists.vue'

/**
 * The result of a finished import (FEAT-IMPORT-GNUCASH 2.7): the counts, the lists of
 * step 2 again, Save report… and Open book. Calm, no celebration (UX-PRINCIPLES P3).
 */
const props = defineProps<{ report: ImportReportDto; bookName: string; ctx: PresentContext }>()
const emit = defineEmits<{ open: [] }>()
const { t } = useI18n()
const platform = usePlatform()
const failure = useFailureReport()
const noteId = useId()
const openButton = useTemplateRef<{ $el: HTMLElement }>('openButton')

const finished = computed(() =>
  t('import.result.finished', {
    n: formatCount(props.report.counts.transactions, props.ctx.format),
    m: formatCount(props.report.balances_checked ?? 0, props.ctx.format),
  }),
)

async function save(): Promise<void> {
  try {
    await platform.saveTextFile(
      t('import.report.file_report', { name: props.bookName }),
      renderReport(props.report, props.ctx),
    )
  } catch (e) {
    failure(e)
  }
}

onMounted(() => {
  openButton.value?.$el.focus()
})
</script>

<template>
  <div class="result">
    <p class="result__text" role="status">{{ finished }}</p>
    <ReportLists :report="report" :ctx="ctx" />
    <p :id="noteId" class="result__note">{{ t('import.result.plaintext_note') }}</p>
    <div class="result__actions">
      <KButton ref="openButton" variant="primary" @click="emit('open')">{{
        t('import.result.open')
      }}</KButton>
      <KButton :aria-describedby="noteId" @click="save">{{
        t('import.result.save_report')
      }}</KButton>
    </div>
  </div>
</template>

<style scoped>
.result {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.result__text {
  margin: 0;
}
.result__note {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.result__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
