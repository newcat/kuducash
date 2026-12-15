<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { ImportGnucashDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { usePlatform } from '@/platform/platform'
import { useFailureReport } from '@/shell/session'
import { formatCount, type PresentContext } from './present'

/**
 * A failed balance check (FEAT-IMPORT-GNUCASH 12.4): KuduCash's mistake, nothing kept. Save
 * details… writes the counts and the full names of the accounts that differ, no amounts.
 */
const props = defineProps<{
  mismatch: Extract<ImportGnucashDto, { kind: 'mismatch' }>
  fileName: string
  ctx: PresentContext
}>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const platform = usePlatform()
const failure = useFailureReport()

function details(): string {
  const n = (v: number) => formatCount(v, props.ctx.format)
  const lines = [
    t('import.failure.details_title'),
    t('import.failure.expected', { n: n(props.mismatch.expected_transactions) }),
    t('import.failure.imported', { n: n(props.mismatch.imported_transactions) }),
    '',
    t('import.failure.accounts', { n: n(props.mismatch.accounts.length) }),
    ...props.mismatch.accounts.map((path) => `- ${path.join(' › ')}`),
  ]
  return `${lines.join('\n')}\n`
}

async function save(): Promise<void> {
  try {
    await platform.saveTextFile(t('import.failure.file', { name: props.fileName }), details())
  } catch (e) {
    failure(e)
  }
}
</script>

<template>
  <div class="failure">
    <KInlineMessage tone="danger">{{ t('error.import.mismatch') }}</KInlineMessage>
    <div class="failure__actions">
      <KButton variant="primary" @click="save">{{ t('import.failure.save_details') }}</KButton>
      <KButton @click="emit('close')">{{ t('import.failure.close') }}</KButton>
    </div>
  </div>
</template>

<style scoped>
.failure {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.failure__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
