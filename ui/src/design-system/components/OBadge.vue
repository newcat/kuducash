<script setup lang="ts">
const { tone = 'neutral' } = defineProps<{
  tone?: 'neutral' | 'info' | 'success' | 'warning' | 'danger'
}>()
</script>

<template>
  <!-- Every badge carries text; colour is never the only signal (UX-PRINCIPLES P10). -->
  <span class="o-badge" :class="`o-badge--${tone}`"><slot /></span>
</template>

<style scoped>
.o-badge {
  display: inline-flex;
  align-items: center;
  padding-inline: var(--o-space-3);
  border: 1px solid transparent;
  border-radius: var(--o-radius-sm);
  font-size: var(--o-text-xs);
  line-height: var(--o-text-xs-lh);
  font-weight: var(--o-weight-semibold);
  white-space: nowrap;
}
.o-badge--neutral {
  background: var(--o-color-surface-sunken);
  color: var(--o-color-text-muted);
}
.o-badge--info {
  background: var(--o-color-info-bg);
  color: var(--o-color-text);
}
.o-badge--success {
  background: var(--o-color-success-bg);
  color: var(--o-color-success);
}
.o-badge--warning {
  background: var(--o-color-warning-bg);
  color: var(--o-color-warning);
}
.o-badge--danger {
  background: var(--o-color-danger-bg);
  color: var(--o-color-danger);
}
@media (forced-colors: active) {
  .o-badge {
    border-color: CanvasText;
  }
}
</style>
