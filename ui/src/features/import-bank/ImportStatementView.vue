<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'
import type { AccountDto, ImportBankFileDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import ImportProgressView from '@/features/import-gnucash/ImportProgressView.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useAllAccounts } from '@/api/queries'
import { showUndoToast } from '@/commands/undo'
import { useFormat } from '@/i18n/context'
import { formatDecimal } from '@/i18n/format/number'
import DiscardImportDialog from './DiscardImportDialog.vue'
import StepColumns from './csv/StepColumns.vue'
import { sourceOf, useStatementFlow } from './flow'
import { confirmDiscardImport, importGuard } from './guard'
import ImportResult from './ImportResult.vue'
import ReviewTable from './ReviewTable.vue'
import StatementPicker from './StatementPicker.vue'
import StepChooseStatement from './StepChooseStatement.vue'
import TargetAccountDialog from './TargetAccountDialog.vue'

/**
 * The statement import view (FEAT-IMPORT-BANK 2): choose the file, read it, pick a statement
 * and an account when needed, and review. `?source=<id>` is a file chosen before the view
 * opened (a dropped file, or the target account dialog).
 */
const props = defineProps<{ account: AccountDto }>()
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const format = useFormat()
const accounts = useAllAccounts()
const querySource = () => (typeof route.query.source === 'string' ? route.query.source : null)
const flow = useStatementFlow(props.account.id, querySource())
const { state } = flow

const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
/** The account the statement goes into now: the one the flow started with, or the proposed. */
const target = computed(() => byId.value.get(flow.target.value) ?? props.account)
const nameOf = (id: string) => byId.value.get(id)?.name ?? ''

// Another file dropped on this view replaces the one being worked on.
watch(querySource, (source) => {
  if (source !== null && state.value.kind !== 'reading') void flow.start(source)
})

// --- Importing and leaving (FEAT-IMPORT-BANK 2.5, 8) ---
/** Decisions are only kept in the review and its result; other states have nothing to lose. */
watch(state, (s, before) => {
  if (s.kind === 'review' || s.kind === 'result') return
  // The Columns step of a file that was being reviewed keeps the review's decisions (a CSV
  // file read again with another layout carries them over).
  const sameFile = sourceOf(before) !== null && sourceOf(before) === sourceOf(s)
  if ((s.kind === 'columns' || s.kind === 'reading') && sameFile) return
  importGuard.dirty.value = false
})
onBeforeRouteLeave(() => confirmDiscardImport())
onBeforeUnmount(() => {
  importGuard.dirty.value = false
  importGuard.request.value?.answer(false)
})

function imported(source: string, done: Extract<ImportBankFileDto, { kind: 'done' }>): void {
  flow.go({ kind: 'result', source, done })
  // Skips and inclusions stay with the lines that are left (2.5).
  importGuard.dirty.value = done.summary.decisions > 0
  const n = (v: number) => formatDecimal(String(v), format.value.formats, 0)
  showUndoToast(
    t(
      'import_bank.result.finished',
      { added: n(done.added), matched: n(done.matched) },
      done.added,
    ),
  )
}
/** Back to the lines that are left, with the summary the import answered. */
function keepReviewing(): void {
  const s = state.value
  if (s.kind === 'result') {
    flow.go({ kind: 'review', source: s.source, summary: s.done.summary, csv: null })
  }
}

/** Leaving the Columns step for another file asks first when a review had decisions. */
async function leaveColumns(): Promise<void> {
  if (await confirmDiscardImport()) {
    importGuard.dirty.value = false
    flow.chooseAnother()
  }
}

const choosingAccount = ref(false)
function chose(id: string): void {
  choosingAccount.value = false
  void flow.chooseAccount(id)
}
const phaseLabel = (phase: string) => t(`import_bank.phase.${phase}`)
</script>

<template>
  <section class="import-bank">
    <ViewHeader :title="t('import_bank.title')" :parent-path="target.name" />
    <StepChooseStatement
      v-if="state.kind === 'choose'"
      :busy="flow.busy.value"
      :problem="state.problem"
      @choose="flow.chooseFile()"
      @file="(f) => flow.upload(f)"
    />
    <div v-else-if="state.kind === 'reading'" aria-live="polite">
      <ImportProgressView
        v-if="flow.slow.value"
        :progress="flow.job.value?.progress.value ?? null"
        start="reading"
        :cancellable="true"
        :phase-label="phaseLabel"
        @cancel="flow.cancel()"
      />
    </div>
    <StatementPicker
      v-else-if="state.kind === 'pick'"
      :statements="state.statements"
      @pick="(i) => flow.pick(i)"
    />
    <div v-else-if="state.kind === 'propose'" class="import-bank__stack">
      <p class="import-bank__text">
        {{ t('import_bank.propose.text', { account: nameOf(state.account) }) }}
      </p>
      <div class="import-bank__actions">
        <OButton variant="primary" @click="flow.useProposed()">{{
          t('import_bank.propose.use', { account: nameOf(state.account) })
        }}</OButton>
        <OButton @click="flow.keepAccount()">{{
          t('import_bank.propose.keep', { account: target.name })
        }}</OButton>
      </div>
    </div>
    <div v-else-if="state.kind === 'wrong_currency'" class="import-bank__stack">
      <OInlineMessage tone="danger">
        {{
          t('import_bank.wrong_currency', {
            statement: state.statement,
            account: target.name,
            currency: state.currency,
          })
        }}
      </OInlineMessage>
      <div class="import-bank__actions">
        <OButton variant="primary" @click="choosingAccount = true">{{
          t('import_bank.choose_other_account')
        }}</OButton>
        <OButton @click="flow.chooseAnother()">{{ t('import_bank.choose_other_file') }}</OButton>
      </div>
      <TargetAccountDialog
        v-if="choosingAccount"
        :currency="state.statement"
        @choose="chose"
        @close="choosingAccount = false"
      />
    </div>
    <div v-else-if="state.kind === 'error'" class="import-bank__stack">
      <OInlineMessage tone="danger">{{ state.message }}</OInlineMessage>
      <div class="import-bank__actions">
        <OButton variant="primary" @click="flow.chooseAnother()">{{
          t('import_bank.choose_other_file')
        }}</OButton>
      </div>
    </div>
    <OEmptyState
      v-else-if="state.kind === 'empty'"
      :title="
        state.why === 'no_lines'
          ? t('import_bank.empty.no_lines')
          : t('import_bank.empty.all_imported', { account: target.name })
      "
      text=""
    >
      <template #actions>
        <OButton variant="primary" @click="flow.chooseAnother()">{{
          t('import_bank.choose_other_file')
        }}</OButton>
      </template>
    </OEmptyState>
    <StepColumns
      v-else-if="state.kind === 'columns'"
      :key="state.source"
      :source="state.source"
      :initial="state.columns"
      :account-name="target.name"
      @continue="(layout) => flow.continueWithLayout(layout)"
      @back="leaveColumns()"
    />
    <div v-else-if="state.kind === 'review'" class="import-bank__stack">
      <div v-if="state.csv !== null" class="import-bank__actions import-bank__csv">
        <OButton @click="flow.changeColumns()">{{ t('import_bank.csv.back') }}</OButton>
        <template v-if="state.csv.saved">
          <OInlineMessage tone="info">
            {{ t('import_bank.csv.saved_layout', { account: target.name }) }}
          </OInlineMessage>
          <OButton variant="ghost" @click="flow.changeColumns()">{{
            t('import_bank.csv.change_columns')
          }}</OButton>
        </template>
      </div>
      <ReviewTable
        :key="state.source"
        :source="state.source"
        :target="target"
        :seed="state.summary"
        @decisions="(n) => (importGuard.dirty.value = n > 0)"
        @imported="(done) => imported(state.kind === 'review' ? state.source : '', done)"
      />
    </div>
    <ImportResult
      v-else-if="state.kind === 'result'"
      :done="state.done"
      @register="router.push(`/accounts/${target.id}`)"
      @continue="keepReviewing()"
    />
    <DiscardImportDialog />
  </section>
</template>

<style scoped>
.import-bank {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.import-bank__stack {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.import-bank__text {
  margin: 0;
}
.import-bank__csv {
  align-items: center;
}
.import-bank__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
