<script setup lang="ts">
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import OIcon from './OIcon.vue'
import OIconButton from './OIconButton.vue'

defineProps<{
  tone: 'info' | 'success' | 'warning' | 'danger'
  details?: string
  dismissible?: boolean
}>()
defineEmits<{ dismiss: [] }>()
const { t } = useI18n()

/** The fixed semantic icons of §10.3. */
const ICONS = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: CircleAlert }
</script>

<template>
  <div class="o-inline-message" :class="`o-inline-message--${tone}`">
    <OIcon :icon="ICONS[tone]" class="o-inline-message__icon" />
    <div class="o-inline-message__body">
      <div><slot /></div>
      <details v-if="details" class="o-inline-message__details">
        <summary>{{ t('ds.message.details') }}</summary>
        <pre>{{ details }}</pre>
      </details>
      <div v-if="$slots.action" class="o-inline-message__action"><slot name="action" /></div>
    </div>
    <OIconButton
      v-if="dismissible"
      :icon="X"
      :label="t('ds.message.dismiss')"
      @click="$emit('dismiss')"
    />
  </div>
</template>

<style scoped>
.o-inline-message {
  display: flex;
  align-items: flex-start;
  gap: var(--o-space-3);
  padding: var(--o-space-4);
  border: 1px solid transparent;
  border-radius: var(--o-radius-md);
  color: var(--o-color-text);
}
.o-inline-message__body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
}
.o-inline-message--info {
  background: var(--o-color-info-bg);
}
.o-inline-message--success {
  background: var(--o-color-success-bg);
}
.o-inline-message--success .o-inline-message__icon {
  color: var(--o-color-success);
}
.o-inline-message--warning {
  background: var(--o-color-warning-bg);
}
.o-inline-message--warning .o-inline-message__icon {
  color: var(--o-color-warning);
}
.o-inline-message--danger {
  background: var(--o-color-danger-bg);
}
.o-inline-message--danger .o-inline-message__icon {
  color: var(--o-color-danger);
}
.o-inline-message__details pre {
  margin: 0;
  font-family: var(--o-font-mono);
  font-size: var(--o-text-xs);
  white-space: pre-wrap;
}
@media (forced-colors: active) {
  .o-inline-message {
    border-color: CanvasText;
  }
}
</style>
