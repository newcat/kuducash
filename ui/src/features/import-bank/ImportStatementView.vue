<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import type { AccountDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import ImportProgressView from '@/features/import-gnucash/ImportProgressView.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useAllAccounts } from '@/api/queries'
import { useStatementFlow } from './flow'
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
    <ReviewTable
      v-else-if="state.kind === 'review'"
      :key="state.source"
      :source="state.source"
      :target="target"
      :seed="state.summary"
    />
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
.import-bank__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
