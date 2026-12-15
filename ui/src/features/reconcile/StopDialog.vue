<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'

/**
 * Stop reconciling (FEAT-RECONCILE 6.3): explains what's kept, then stops. It's undoable,
 * so this is a short explanation, not a confirmation dialog.
 */
defineProps<{ pending?: boolean }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ stop: [] }>()
const { t } = useI18n()
</script>

<template>
  <KDialog v-model:open="open" :title="t('reconcile.stop_dialog.title')">
    <p class="stop__text">{{ t('reconcile.stop_dialog.text') }}</p>
    <footer class="stop__footer">
      <KButton @click="open = false">{{ t('reconcile.stop_dialog.cancel') }}</KButton>
      <KButton variant="primary" :pending="pending" @click="emit('stop')">
        {{ t('reconcile.stop_dialog.confirm') }}
      </KButton>
    </footer>
  </KDialog>
</template>

<style scoped>
.stop__text {
  margin: 0;
}
.stop__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
  margin-block-start: var(--k-space-5);
}
</style>
