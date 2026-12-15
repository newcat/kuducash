<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'

/** The core can't continue (UX-APP-SHELL 1): a full-window message with the next step (P8). */
const props = defineProps<{ error: KuduCashError }>()
const emit = defineEmits<{ retry: [] }>()
const i18n = useI18n()
const { t } = i18n
const presented = computed(() => presentError(props.error, t, (key) => i18n.te(key)))
</script>

<template>
  <main class="fatal">
    <h1 class="fatal__title" tabindex="-1">{{ t('shell.fatal.title') }}</h1>
    <KInlineMessage tone="danger" :details="presented.details">
      {{ presented.message }}
      <template #action>
        <KButton variant="primary" @click="emit('retry')">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
  </main>
</template>

<style scoped>
.fatal {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
  max-inline-size: calc(var(--k-space-9) * 10);
  margin-inline: auto;
  padding: var(--k-space-9) var(--k-space-6);
}
.fatal__title {
  margin: 0;
  font-size: var(--k-text-xl);
  line-height: var(--k-text-xl-lh);
}
</style>
