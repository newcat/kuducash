<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { ImportBankFileDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import { useFormat } from '@/i18n/context'
import { formatDecimal } from '@/i18n/format/number'

/** What the import did (FEAT-IMPORT-BANK 8): plain words, then where to go on. */
const props = defineProps<{ done: Extract<ImportBankFileDto, { kind: 'done' }> }>()
const emit = defineEmits<{ register: []; continue: [] }>()
const { t } = useI18n()
const format = useFormat()
const n = (v: number) => formatDecimal(String(v), format.value.formats, 0)
const text = () =>
  t(
    'import_bank.result.finished',
    { added: n(props.done.added), matched: n(props.done.matched) },
    props.done.added,
  )
defineExpose({ text })
</script>

<template>
  <div class="result" role="status">
    <p class="result__text">{{ text() }}</p>
    <div class="result__actions">
      <OButton :variant="done.left === 0 ? 'primary' : 'secondary'" @click="emit('register')">{{
        t('import_bank.result.show')
      }}</OButton>
      <OButton v-if="done.left > 0" variant="primary" @click="emit('continue')">{{
        t('import_bank.result.continue', { n: n(done.left) })
      }}</OButton>
    </div>
  </div>
</template>

<style scoped>
.result {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.result__text {
  margin: 0;
}
.result__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
