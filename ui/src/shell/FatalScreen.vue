<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { OcashError } from '@/api/errors'
import { presentError } from '@/api/present'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'

/** The core can't continue (UX-APP-SHELL 1): a full-window message with the next step (P8). */
const props = defineProps<{ error: OcashError }>()
const emit = defineEmits<{ retry: [] }>()
const i18n = useI18n()
const { t } = i18n
const presented = computed(() => presentError(props.error, t, (key) => i18n.te(key)))
</script>

<template>
  <main class="fatal">
    <h1 class="fatal__title" tabindex="-1">{{ t('shell.fatal.title') }}</h1>
    <OInlineMessage tone="danger" :details="presented.details">
      {{ presented.message }}
      <template #action>
        <OButton variant="primary" @click="emit('retry')">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
  </main>
</template>

<style scoped>
.fatal {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
  max-inline-size: calc(var(--o-space-9) * 10);
  margin-inline: auto;
  padding: var(--o-space-9) var(--o-space-6);
}
.fatal__title {
  margin: 0;
  font-size: var(--o-text-xl);
  line-height: var(--o-text-xl-lh);
}
</style>
