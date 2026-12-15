<script setup lang="ts">
import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import KIcon from './KIcon.vue'
import KIconButton from './KIconButton.vue'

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
  <div class="k-inline-message" :class="`k-inline-message--${tone}`">
    <KIcon :icon="ICONS[tone]" class="k-inline-message__icon" />
    <div class="k-inline-message__body">
      <div><slot /></div>
      <details v-if="details" class="k-inline-message__details">
        <summary>{{ t('ds.message.details') }}</summary>
        <pre>{{ details }}</pre>
      </details>
      <div v-if="$slots.action" class="k-inline-message__action"><slot name="action" /></div>
    </div>
    <KIconButton
      v-if="dismissible"
      :icon="X"
      :label="t('ds.message.dismiss')"
      @click="$emit('dismiss')"
    />
  </div>
</template>

<style scoped>
.k-inline-message {
  display: flex;
  align-items: flex-start;
  gap: var(--k-space-3);
  padding: var(--k-space-4);
  border: 1px solid transparent;
  border-radius: var(--k-radius-md);
  color: var(--k-color-text);
}
.k-inline-message__body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.k-inline-message--info {
  background: var(--k-color-info-bg);
}
.k-inline-message--success {
  background: var(--k-color-success-bg);
}
.k-inline-message--success .k-inline-message__icon {
  color: var(--k-color-success);
}
.k-inline-message--warning {
  background: var(--k-color-warning-bg);
}
.k-inline-message--warning .k-inline-message__icon {
  color: var(--k-color-warning);
}
.k-inline-message--danger {
  background: var(--k-color-danger-bg);
}
.k-inline-message--danger .k-inline-message__icon {
  color: var(--k-color-danger);
}
.k-inline-message__details pre {
  margin: 0;
  font-family: var(--k-font-mono);
  font-size: var(--k-text-xs);
  white-space: pre-wrap;
}
@media (forced-colors: active) {
  .k-inline-message {
    border-color: CanvasText;
  }
}
</style>
