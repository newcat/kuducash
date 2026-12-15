<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { printoutLines } from './recovery-key'

/**
 * The print-only recovery-key sheet (FEAT-BOOK-ENCRYPTION 4.2, plan decision 8). It's part of
 * the step, so the key never passes through shared state; printing hides everything else.
 */
const props = defineProps<{ recoveryKey: string; bookName: string; date: DateText }>()
const { t } = useI18n()
const ctx = useFormat()
const lines = computed(() =>
  printoutLines(
    (key, params) => t(key, params ?? {}),
    props.bookName,
    formatDate(props.date, ctx.value, 'long'),
    props.recoveryKey,
  ),
)
const groups = computed(() => props.recoveryKey.split('-'))
</script>

<template>
  <section class="recovery-printout" aria-hidden="true">
    <p class="recovery-printout__app">KuduCash</p>
    <h2 class="recovery-printout__title">{{ lines.title }}</h2>
    <p>{{ lines.date }}</p>
    <p class="recovery-printout__key">
      <template v-for="(g, i) in groups" :key="i"
        >{{ g }}<template v-if="i < groups.length - 1">-</template></template
      >
    </p>
    <ol class="recovery-printout__steps">
      <li v-for="line in lines.instructions" :key="line">{{ line }}</li>
    </ol>
  </section>
</template>

<style scoped>
.recovery-printout {
  display: none;
}
.recovery-printout__app {
  font-weight: var(--k-weight-semibold);
}
.recovery-printout__key {
  font-family: var(--k-font-mono);
  font-size: var(--k-text-xl);
  word-spacing: var(--k-space-2);
}
</style>

<style>
/* Printing the step prints only the sheet (FEAT-BOOK-ENCRYPTION 4.2). */
@media print {
  body * {
    visibility: hidden;
  }
  .recovery-printout,
  .recovery-printout * {
    visibility: visible;
  }
  .recovery-printout {
    display: block !important;
    position: absolute;
    inset: 0;
  }
}
</style>
