<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { ImportSourceDto } from '@/api/generated/types'
import ViewHeader from '@/shell/ViewHeader.vue'
import StepChooseFile from './StepChooseFile.vue'

/**
 * The GnuCash import (FEAT-IMPORT-GNUCASH 2): a full-window flow in the start state, like
 * the setup flow. `?source=<id>` is an import source made before the flow opened (a
 * dropped file), which starts at step 2.
 */
const { t } = useI18n()
const route = useRoute()
const router = useRouter()

const source = computed(() => (typeof route.query.source === 'string' ? route.query.source : null))
const step = computed<'choose' | 'check'>(() => (source.value === null ? 'choose' : 'check'))
const STEP_TITLE = { choose: 'import.steps.choose', check: 'import.steps.check' } as const
const number = computed(() => (step.value === 'choose' ? 1 : 2))
const indicator = computed(() =>
  t('setup.step', { n: String(number.value), step: t(STEP_TITLE[step.value]) }),
)

function chosen(s: ImportSourceDto): void {
  void router.replace({ path: '/start/import', query: { source: s.source } })
}
function cancel(): void {
  void router.push('/start')
}
function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented) return
  e.preventDefault()
  cancel()
}
</script>

<template>
  <section class="import" @keydown="onKeydown">
    <ViewHeader :title="t('import.title')" />
    <div class="import__indicator">
      <p class="import__step">{{ indicator }}</p>
      <div class="import__track" aria-hidden="true">
        <div class="import__bar" :style="{ inlineSize: `${number * 25}%` }" />
      </div>
    </div>
    <h2 class="import__title">{{ t(STEP_TITLE[step]) }}</h2>
    <StepChooseFile v-if="step === 'choose'" @chosen="chosen" @cancel="cancel" />
  </section>
</template>

<style scoped>
.import {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
  max-inline-size: var(--o-measure);
  margin-inline: auto;
}
.import__indicator {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.import__step {
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.import__track {
  block-size: var(--o-space-1);
  border-radius: var(--o-radius-md);
  background: var(--o-color-border-subtle);
  overflow: hidden;
}
.import__bar {
  block-size: 100%;
  background: var(--o-color-accent);
}
.import__title {
  margin: 0;
  font-size: var(--o-text-lg);
}
</style>
