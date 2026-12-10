<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import { fullName } from '@/features/register/present'
import { statementEligible } from './eligible'

/**
 * Which account is the statement for? (FEAT-IMPORT-BANK 1.2, 1.4.) Lists only the accounts
 * a statement can be imported into.
 */
/** Only accounts in this currency (a wrong-currency retry, section 2.4). */
const props = defineProps<{ currency?: string }>()
const emit = defineEmits<{ choose: [accountId: string]; close: [] }>()
const { t } = useI18n()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const byId = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const symbolOf = (id: string) => (commodities.data.value ?? []).find((c) => c.id === id)?.symbol
const options = computed(() =>
  (accounts.data.value ?? [])
    .filter((a) => !a.hidden && statementEligible(a, commodities.data.value ?? []))
    .filter((a) => props.currency === undefined || symbolOf(a.commodity) === props.currency)
    .map((a) => ({ value: a.id, label: fullName(a, byId.value) }))
    .sort((x, y) => x.label.localeCompare(y.label)),
)
const chosen = ref<string | null>(null)
</script>

<template>
  <ODialog v-model:open="open" :title="t('import_bank.target.title')">
    <form
      class="target-dialog"
      novalidate
      @submit.prevent="chosen !== null && emit('choose', chosen)"
    >
      <p v-if="options.length === 0" class="target-dialog__none">
        {{ t('import_bank.target.none') }}
      </p>
      <OField v-else :label="t('import_bank.target.label')">
        <OCombobox v-model="chosen" :options="options" :label="t('import_bank.target.label')" />
      </OField>
      <footer class="target-dialog__footer">
        <OButton @click="emit('close')">{{ t('import_bank.target.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :disabled="chosen === null">
          {{ t('import_bank.target.submit') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.target-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.target-dialog__none {
  margin: 0;
}
.target-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
