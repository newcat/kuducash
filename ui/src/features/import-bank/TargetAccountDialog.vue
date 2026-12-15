<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import { usePrefsStore } from '@/stores/prefs'
import { targetAccountOptions } from './eligible'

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
const prefs = usePrefsStore()
const options = computed(() =>
  targetAccountOptions(
    accounts.data.value ?? [],
    commodities.data.value ?? [],
    props.currency,
    prefs.language,
  ),
)
const chosen = ref<string | null>(null)
</script>

<template>
  <KDialog v-model:open="open" :title="t('import_bank.target.title')">
    <form
      class="target-dialog"
      novalidate
      @submit.prevent="chosen !== null && emit('choose', chosen)"
    >
      <p v-if="options.length === 0" class="target-dialog__none">
        {{ t('import_bank.target.none') }}
      </p>
      <KField v-else :label="t('import_bank.target.label')">
        <KCombobox v-model="chosen" :options="options" :label="t('import_bank.target.label')" />
      </KField>
      <footer class="target-dialog__footer">
        <KButton @click="emit('close')">{{ t('import_bank.target.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="chosen === null">
          {{ t('import_bank.target.submit') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.target-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.target-dialog__none {
  margin: 0;
}
.target-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
