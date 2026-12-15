<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { ImportGnucashDto, ImportSourceDto, ProtectionDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KButton from '@/design-system/components/KButton.vue'
import { useToast } from '@/design-system/components/toast'
import StepBook from '@/features/book/create/StepBook.vue'
import StepProtection from '@/features/book/create/StepProtection.vue'
import { joinPath } from '@/features/book/create/setup'
import RecoveryKeyStep from '@/features/protection/RecoveryKeyStep.vue'
import { useFormat } from '@/i18n/context'
import { defaultCurrency } from '@/i18n/region-currency'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { broadcast } from '@/shell/tabs'
import { usePrefsStore } from '@/stores/prefs'
import { useRecentBooks } from '@/stores/recent'
import { rememberWebFile, useShellStore, type BookTarget } from '@/stores/shell'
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
import ImportFailure from './ImportFailure.vue'
import ImportProgressView from './ImportProgressView.vue'
import ImportResult from './ImportResult.vue'
import type { PresentContext } from './present'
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
const platform = usePlatform()
const desktop = platform.mode === 'desktop'
const prefs = usePrefsStore()
const shell = useShellStore()
const recent = useRecentBooks()
const toast = useToast()
const format = useFormat()
const ctx = computed<PresentContext>(() => ({
  t: (k, p) => t(k, p ?? {}),
  format: format.value,
  expert: prefs.prefs.expert,
}))

// Step 3's fields, filled from the check when it's ready (section 2.4).
const name = ref('')
const currency = ref<string | null>(null)
const folder = ref('')
const previewName = ref<string | null>(null)
const fileName = computed(() => previewName.value ?? `${name.value.trim()}.kuducash`)
/** The message of a failed import, shown on step 4 (cancelled, folder gone…). */
const importError = ref<string | null>(null)
/** A protected book's recovery key, shown before the result (FEAT-BOOK-CREATE 2.3). */
const recoveryKey = ref<string | null>(null)
/** The file the imported book lands in; the shell opens it from the result. */
const target = shallowRef<BookTarget | null>(null)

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
    KuduCashError.from(e),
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
  if (after.step === 'check' && before.step === 'checking' && after.check.ready) {
    name.value = after.check.report.suggested_name
    currency.value = after.check.report.suggested_currency ?? defaultCurrency(prefs.formats)
  }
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
    const err = KuduCashError.from(e)
    // Cancelled: back to step 1 without a message.
    dispatch({ type: 'check_failed', problem: err.code === 'import.cancelled' ? null : message(e) })
    if (err.isSession || err.code === 'client.network') report(e)
  } finally {
    job.value = null
  }
}

/**
 * Runs the import with the protection chosen on step 4. The passphrase lives only in this
 * call's request (NFR-SECURITY 7.2), never in the flow's state.
 */
async function runImport(protection: ProtectionDto, remember: boolean): Promise<void> {
  const s = state.value
  if (s.step !== 'protection') return
  importError.value = null
  dispatch({ type: 'import' })
  const j = runImportJob<ImportGnucashDto>(client, s.source, () =>
    client.call('import_gnucash', {
      source: s.source,
      folder: desktop ? folder.value : null,
      name: name.value.trim(),
      default_currency: currency.value ?? 'EUR',
      protection,
      remember,
      texts: importTexts((k, p) => t(k, p ?? {})),
    }),
  )
  job.value = j
  try {
    const result = await j.result
    if (result.kind === 'done') {
      target.value = desktop
        ? {
            mode: 'desktop',
            path: joinPath(folder.value, result.file_name),
            name: result.book.name,
          }
        : { mode: 'web', file: result.file_name }
      if (target.value.mode === 'desktop') recent.touch(target.value.path, result.book.name)
      // A reload on the result finds the session and opens the book.
      else rememberWebFile(target.value.file)
      recoveryKey.value = result.recovery_key
    }
    dispatch({ type: 'imported', result })
  } catch (e) {
    const err = KuduCashError.from(e)
    importError.value = message(e)
    dispatch({ type: 'import_failed' })
    if (err.isSession || err.code === 'client.network') report(e)
  } finally {
    job.value = null
  }
}

/** Leaves the flow on the imported book (section 2.7, Open book). */
function openBook(): void {
  const s = state.value
  if (s.step !== 'result' || target.value === null) return
  shell.opened(s.done.book, target.value)
  if (target.value.mode === 'web') broadcast({ type: 'unlocked' })
  toast.show({ text: t('import.result.opened'), tone: 'success' })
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
  // The result has a book already: Esc doesn't leave it unopened.
  if (state.value.step === 'result') return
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
    <h2 v-if="!(state.step === 'result' && recoveryKey)" class="import__title">
      {{ t(step.title) }}
    </h2>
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
    <StepBook
      v-else-if="state.step === 'book'"
      v-model:name="name"
      v-model:currency="currency"
      v-model:folder="folder"
      v-model:file-name="previewName"
      @continue="dispatch({ type: 'continue' })"
    >
      <template #actions>
        <div class="import__actions">
          <KButton type="submit" variant="primary">{{ t('setup.continue') }}</KButton>
          <KButton @click="dispatch({ type: 'back' })">{{ t('setup.back') }}</KButton>
          <KButton variant="ghost" @click="dispatch({ type: 'cancel' })">{{
            t('setup.cancel')
          }}</KButton>
        </div>
      </template>
    </StepBook>
    <StepProtection
      v-else-if="state.step === 'protection'"
      :name="name.trim()"
      :currency="currency ?? 'EUR'"
      :folder="folder"
      :file-name="fileName"
      :submit="runImport"
      :error="importError"
    >
      <template #actions>
        <div class="import__actions">
          <KButton type="submit" variant="primary">{{ t('import.protection.import') }}</KButton>
          <KButton @click="dispatch({ type: 'back' })">{{ t('setup.back') }}</KButton>
          <KButton variant="ghost" @click="dispatch({ type: 'cancel' })">{{
            t('setup.cancel')
          }}</KButton>
        </div>
      </template>
    </StepProtection>
    <ImportProgressView
      v-else-if="state.step === 'importing'"
      :progress="job?.progress.value ?? null"
      start="reading"
      :cancellable="true"
      @cancel="cancelJob"
    />
    <RecoveryKeyStep
      v-else-if="state.step === 'result' && recoveryKey"
      :recovery-key="recoveryKey"
      :book-name="state.done.book.name"
      @done="recoveryKey = null"
      @skipped="recoveryKey = null"
    />
    <ImportResult
      v-else-if="state.step === 'result'"
      :report="state.done.report"
      :book-name="state.done.book.name"
      :ctx="ctx"
      @open="openBook"
    />
    <ImportFailure
      v-else-if="state.step === 'failure'"
      :mismatch="state.mismatch"
      :file-name="name.trim()"
      :ctx="ctx"
      @close="dispatch({ type: 'cancel' })"
    />
  </section>
</template>

<style scoped>
.import {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
  max-inline-size: var(--k-measure);
  margin-inline: auto;
}
.import__indicator {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
}
.import__step {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.import__track {
  block-size: var(--k-space-1);
  border-radius: var(--k-radius-md);
  background: var(--k-color-border-subtle);
  overflow: hidden;
}
.import__bar {
  block-size: 100%;
  background: var(--k-color-accent);
}
.import__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
.import__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
</style>
