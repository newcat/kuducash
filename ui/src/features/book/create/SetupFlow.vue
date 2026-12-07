<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { BookInfoDto, CreateBookDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import RecoveryKeyStep from '@/features/protection/RecoveryKeyStep.vue'
import { defaultCurrency } from '@/i18n/region-currency'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { broadcast } from '@/shell/tabs'
import { usePrefsStore } from '@/stores/prefs'
import { useRecentBooks } from '@/stores/recent'
import { useToast } from '@/design-system/components/toast'
import { rememberWebFile, useShellStore, type BookTarget } from '@/stores/shell'
import { beforeCreation, canGoBack, next, previous, stepNumber, type Step } from './setup'
import { newRow, type AccountRow } from './rows'
import StepAccounts from './StepAccounts.vue'
import StepBook from './StepBook.vue'
import StepCategories from './StepCategories.vue'
import StepProtection from './StepProtection.vue'

/**
 * The setup flow (FEAT-BOOK-CREATE 2): a full-window flow in the start state. The book is
 * created at the end of step 2; the shell switches to the open book only when the flow
 * ends, so steps 3 and 4 stay in this full-window layout.
 */
const { t } = useI18n()
const router = useRouter()
const platform = usePlatform()
const prefs = usePrefsStore()
const shell = useShellStore()
const recent = useRecentBooks()
const toast = useToast()
const desktop = platform.mode === 'desktop'

const step = ref<Step>('book')
const name = ref(t('setup.book.default_name'))
const currency = ref<string | null>(defaultCurrency(prefs.formats))
const folder = ref('')
const previewName = ref<string | null>(null)

/** The created book and where it lives; set at the end of step 2. */
const created = shallowRef<{ book: BookInfoDto; target: BookTarget } | null>(null)
/** Shown once in the recovery-key step, then dropped (FEAT-BOOK-ENCRYPTION 3). */
const recoveryKey = ref<string | null>(null)
const accountsCreated = ref(false)
/** Step 3's rows, kept here so Back from step 4 finds them as they were. */
const rows = ref<AccountRow[]>([])
const ctx = computed(() => ({
  recoveryKey: recoveryKey.value !== null,
  accountsCreated: accountsCreated.value,
}))

const STEP_TITLE: Record<Step, string> = {
  book: 'setup.steps.book',
  protection: 'setup.steps.protection',
  recovery: 'setup.steps.protection',
  accounts: 'setup.steps.accounts',
  categories: 'setup.steps.categories',
}
/** The heading of each step; the indicator uses the short titles above. */
const STEP_HEADING: Record<Step, string> = {
  ...STEP_TITLE,
  accounts: 'setup.accounts.title',
  categories: 'setup.categories.title',
}
const number = computed(() => stepNumber(step.value))
const indicator = computed(() =>
  t('setup.step', { n: String(number.value), step: t(STEP_TITLE[step.value]) }),
)
const fileName = computed(() => previewName.value ?? `${name.value.trim()}.ocash`)

function joinPath(dir: string, file: string): string {
  const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/'
  return dir.endsWith(sep) ? dir + file : dir + sep + file
}

function advance(): void {
  const to = next(step.value, ctx.value)
  if (to === null) finish()
  else enter(to)
}

function enter(to: Step): void {
  if (to === 'accounts' && rows.value.length === 0) {
    const main = currency.value ?? 'EUR'
    rows.value = [
      newRow('bank', t('setup.accounts.checking'), main),
      newRow('cash', t('setup.accounts.cash'), main),
    ]
  }
  step.value = to
}

function back(): void {
  const to = previous(step.value)
  if (to && canGoBack(step.value, ctx.value)) step.value = to
}

function accountsDone(created: boolean): void {
  accountsCreated.value = created
  advance()
}

function cancel(): void {
  if (beforeCreation(step.value)) void router.push('/start')
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape' || e.defaultPrevented) return
  if (!beforeCreation(step.value)) return
  e.preventDefault()
  cancel()
}

function onCreated(dto: CreateBookDto): void {
  const target: BookTarget = desktop
    ? { mode: 'desktop', path: joinPath(folder.value, dto.file_name), name: dto.book.name }
    : { mode: 'web', file: dto.file_name }
  created.value = { book: dto.book, target }
  if (target.mode === 'desktop') recent.touch(target.path, dto.book.name)
  // A reload during steps 3 and 4 finds the session and opens the book (FEAT-BOOK-CREATE-AC10).
  else rememberWebFile(target.file)
  recoveryKey.value = dto.recovery_key
  advance()
}

function recoveryDone(): void {
  recoveryKey.value = null
  enter('accounts')
}

/** Leaves the flow on the open book (FEAT-BOOK-CREATE 2, After setup). */
function finish(): void {
  const c = created.value
  if (!c) return
  recoveryKey.value = null
  shell.opened(c.book, c.target)
  if (c.target.mode === 'web') broadcast({ type: 'unlocked' })
  // No celebration, only a toast (UX-PRINCIPLES P3).
  toast.show({ text: t('setup.ready'), tone: 'success' })
}
</script>

<template>
  <section class="setup" @keydown="onKeydown">
    <ViewHeader :title="t('setup.title')" />
    <div class="setup__indicator">
      <p class="setup__step">{{ indicator }}</p>
      <div class="setup__track" aria-hidden="true">
        <div class="setup__bar" :style="{ inlineSize: `${number * 25}%` }" />
      </div>
    </div>
    <h2 v-if="step !== 'recovery'" class="setup__title">{{ t(STEP_HEADING[step]) }}</h2>
    <StepBook
      v-if="step === 'book'"
      v-model:name="name"
      v-model:currency="currency"
      v-model:folder="folder"
      v-model:file-name="previewName"
      @continue="advance"
    >
      <template #actions>
        <div class="setup__actions">
          <OButton type="submit" variant="primary">{{ t('setup.continue') }}</OButton>
          <OButton variant="ghost" @click="cancel">{{ t('setup.cancel') }}</OButton>
        </div>
      </template>
    </StepBook>
    <StepProtection
      v-else-if="step === 'protection'"
      :name="name.trim()"
      :currency="currency ?? 'EUR'"
      :folder="folder"
      :file-name="fileName"
      @created="onCreated"
    >
      <template #actions="{ pending }">
        <div class="setup__actions">
          <OButton type="submit" variant="primary" :pending="pending">{{
            t('setup.protection.create')
          }}</OButton>
          <OButton :disabled="pending" @click="back">{{ t('setup.back') }}</OButton>
          <OButton variant="ghost" :disabled="pending" @click="cancel">{{
            t('setup.cancel')
          }}</OButton>
        </div>
      </template>
    </StepProtection>
    <RecoveryKeyStep
      v-else-if="step === 'recovery' && recoveryKey && created"
      :recovery-key="recoveryKey"
      :book-name="created.book.name"
      @done="recoveryDone"
      @skipped="recoveryDone"
    />
    <StepAccounts
      v-else-if="step === 'accounts'"
      v-model:rows="rows"
      :main-currency="currency ?? 'EUR'"
      @done="accountsDone"
    >
      <template #actions="{ pending }">
        <div class="setup__actions">
          <OButton type="submit" variant="primary" :pending="pending">{{
            t('setup.continue')
          }}</OButton>
          <OButton variant="ghost" :disabled="pending" @click="accountsDone(false)">{{
            t('setup.skip')
          }}</OButton>
        </div>
      </template>
    </StepAccounts>
    <StepCategories v-else-if="step === 'categories'" @done="finish">
      <template #actions="{ pending }">
        <div class="setup__actions">
          <OButton type="submit" variant="primary" :pending="pending">{{
            t('setup.finish')
          }}</OButton>
          <OButton v-if="canGoBack(step, ctx)" :disabled="pending" @click="back">{{
            t('setup.back')
          }}</OButton>
          <OButton variant="ghost" :disabled="pending" @click="finish">{{
            t('setup.skip')
          }}</OButton>
        </div>
      </template>
    </StepCategories>
  </section>
</template>

<style scoped>
.setup {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
  max-inline-size: var(--o-measure);
  margin-inline: auto;
}
.setup__indicator {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.setup__step {
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.setup__track {
  block-size: var(--o-space-1);
  border-radius: var(--o-radius-md);
  background: var(--o-color-border-subtle);
  overflow: hidden;
}
.setup__bar {
  block-size: 100%;
  background: var(--o-color-accent);
}
.setup__title {
  margin: 0;
  font-size: var(--o-text-lg);
}
.setup__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
