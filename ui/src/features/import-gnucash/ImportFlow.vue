<script setup lang="ts">
import { computed, onBeforeUnmount, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { OcashError } from '@/api/errors'
import type { ImportSourceDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useFailureReport } from '@/shell/session'
import {
  canLeave,
  initial,
  sourceOf,
  stepOf,
  transition,
  type FlowEvent,
  type FlowState,
} from './flow'
import ImportProgressView from './ImportProgressView.vue'
import { importTexts, runImportJob, type ImportJob } from './queries'
import StepCheck from './StepCheck.vue'
import StepChooseFile from './StepChooseFile.vue'

/**
 * The GnuCash import (FEAT-IMPORT-GNUCASH 2): a full-window flow in the start state, like
 * the setup flow. `?source=<id>` is an import source made before the flow opened (a
 * dropped file), which starts with its check.
 */
const i18n = useI18n()
const { t } = i18n
const route = useRoute()
const router = useRouter()
const client = useClient()
const report = useFailureReport()

const state = shallowRef<FlowState>(
  initial(typeof route.query.source === 'string' ? route.query.source : null),
)
const job = shallowRef<ImportJob<unknown> | null>(null)

const step = computed(() => stepOf(state.value))
const indicator = computed(() =>
  t('setup.step', { n: String(step.value.n), step: t(step.value.title) }),
)

function message(e: unknown): string {
  return presentError(
    OcashError.from(e),
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message
}

/** Moves on; a source the new state no longer holds is discarded (rule 2.1). */
function dispatch(e: FlowEvent): void {
  const before = state.value
  const after = transition(before, e)
  if (after === before) return
  state.value = after
  const gone = sourceOf(before)
  if (gone !== null && gone !== sourceOf(after)) {
    client.call('discard_import_source', { source: gone }).catch(() => undefined)
  }
  if (after.step === 'checking') void runCheck(after.source)
  if (after.step === 'left') void router.push('/start')
}

async function runCheck(source: string): Promise<void> {
  const j = runImportJob(client, source, () =>
    client.call('import_check', { source, texts: importTexts((k, p) => t(k, p ?? {})) }),
  )
  job.value = j
  try {
    dispatch({ type: 'checked', check: await j.result })
  } catch (e) {
    const err = OcashError.from(e)
    // Cancelled: back to step 1 without a message.
    dispatch({ type: 'check_failed', problem: err.code === 'import.cancelled' ? null : message(e) })
    if (err.isSession || err.code === 'client.network') report(e)
  } finally {
    job.value = null
  }
}

function chosen(s: ImportSourceDto): void {
  dispatch({ type: 'chosen', source: s.source })
}
function cancelJob(): void {
  job.value?.cancel().catch(report)
}
function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented || !canLeave(state.value)) return
  e.preventDefault()
  if (state.value.step === 'checking') cancelJob()
  dispatch({ type: 'cancel' })
}

// A source made before the flow opened (a dropped file) is checked right away.
if (state.value.step === 'checking') void runCheck(state.value.source)

// Leaving the route any other way drops the source too.
onBeforeUnmount(() => {
  const source = sourceOf(state.value)
  if (source !== null) client.call('discard_import_source', { source }).catch(() => undefined)
})
</script>

<template>
  <section class="import" @keydown="onKeydown">
    <ViewHeader :title="t('import.title')" />
    <div class="import__indicator">
      <p class="import__step">{{ indicator }}</p>
      <div class="import__track" aria-hidden="true">
        <div class="import__bar" :style="{ inlineSize: `${String(step.n * 25)}%` }" />
      </div>
    </div>
    <h2 class="import__title">{{ t(step.title) }}</h2>
    <StepChooseFile
      v-if="state.step === 'choose'"
      :problem="state.problem"
      @chosen="chosen"
      @cancel="dispatch({ type: 'cancel' })"
    />
    <ImportProgressView
      v-else-if="state.step === 'checking'"
      :progress="job?.progress.value ?? null"
      start="reading"
      :cancellable="true"
      @cancel="cancelJob"
    />
    <StepCheck
      v-else-if="state.step === 'check'"
      :source="state.source"
      :check="state.check"
      @continue="dispatch({ type: 'continue' })"
      @choose-another="dispatch({ type: 'choose_another' })"
      @cancel="dispatch({ type: 'cancel' })"
    />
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
