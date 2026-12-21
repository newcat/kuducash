<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import KConfirmDialog from '@/design-system/components/KConfirmDialog.vue'
import { useToast } from '@/design-system/components/toast'
import { useFailureReport } from '@/shell/session'
import { deleteMessage, type Translate } from './present'
import { useProviderMutations } from './queries'

/**
 * Delete… confirmation (FEAT-PRICE-PROVIDERS 2.4). Deleting can't be undone (DOM-PRICE-PROVIDER
 * 1.2), so it asks. The caller shows it with `v-if`; `deleted` or `close` ends it.
 */
const props = defineProps<{
  provider: { id: string; name: string; securities: number; currencies: number }
}>()
const emit = defineEmits<{ deleted: []; close: [] }>()
const { t } = useI18n()
const toast = useToast()
const report = useFailureReport()
const mutations = useProviderMutations()
const tr: Translate = (key, params, plural) => t(key, params, plural)

const message = deleteMessage(
  props.provider.name,
  props.provider.securities,
  props.provider.currencies,
  tr,
)

async function confirm(): Promise<void> {
  try {
    await mutations.remove(props.provider.id)
  } catch (e) {
    report(e)
    emit('close')
    return
  }
  toast.show({ text: t('price_providers.delete.done', { name: props.provider.name }) })
  emit('deleted')
  emit('close')
}
</script>

<template>
  <KConfirmDialog
    :open="true"
    :title="message.title"
    :consequence="message.consequence"
    :confirm-label="t('price_providers.delete.confirm')"
    @confirm="confirm"
    @cancel="emit('close')"
  />
</template>
