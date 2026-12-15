<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import { importGuard } from './guard'

/** "Discard this import?" (FEAT-IMPORT-BANK 2.5): Keep working is the default and Esc. */
const { t } = useI18n()
const open = computed({
  get: () => importGuard.request.value !== null,
  set: (v: boolean) => {
    if (!v) importGuard.request.value?.answer(false)
  },
})
</script>

<template>
  <KDialog v-model:open="open" :title="t('import_bank.discard.title')">
    <p class="discard__text">{{ t('import_bank.discard.text') }}</p>
    <footer class="discard__footer">
      <KButton variant="primary" @click="importGuard.request.value?.answer(false)">{{
        t('import_bank.discard.keep')
      }}</KButton>
      <KButton @click="importGuard.request.value?.answer(true)">{{
        t('import_bank.discard.discard')
      }}</KButton>
    </footer>
  </KDialog>
</template>

<style scoped>
.discard__text {
  margin: 0 0 var(--k-space-5);
}
.discard__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
