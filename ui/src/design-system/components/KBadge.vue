<script setup lang="ts">
const { tone = 'neutral' } = defineProps<{
  tone?: 'neutral' | 'info' | 'success' | 'warning' | 'danger'
}>()
</script>

<template>
  <!-- Every badge carries text; colour is never the only signal (UX-PRINCIPLES P10). -->
  <span class="k-badge" :class="`k-badge--${tone}`"><slot /></span>
</template>

<style scoped>
.k-badge {
  display: inline-flex;
  align-items: center;
  padding-inline: var(--k-space-3);
  border: 1px solid transparent;
  border-radius: var(--k-radius-sm);
  font-size: var(--k-text-xs);
  line-height: var(--k-text-xs-lh);
  font-weight: var(--k-weight-semibold);
  white-space: nowrap;
}
.k-badge--neutral {
  background: var(--k-color-surface-sunken);
  color: var(--k-color-text-muted);
}
.k-badge--info {
  background: var(--k-color-info-bg);
  color: var(--k-color-text);
}
.k-badge--success {
  background: var(--k-color-success-bg);
  color: var(--k-color-success);
}
.k-badge--warning {
  background: var(--k-color-warning-bg);
  color: var(--k-color-warning);
}
.k-badge--danger {
  background: var(--k-color-danger-bg);
  color: var(--k-color-danger);
}
@media (forced-colors: active) {
  .k-badge {
    border-color: CanvasText;
  }
}
</style>
