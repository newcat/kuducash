<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { CommodityDto, SecurityDraftDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { queryKeys, useKuduCashMutation } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'

/** Expert mode's "Add security…" (FEAT-ACCOUNTS resolved question 5; DOM-MONEY rule 1). */
const emit = defineEmits<{ close: []; created: [commodity: CommodityDto] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const queryClient = useQueryClient()

const namespace = ref('')
const symbol = ref('')
const name = ref('')
const scale = ref('4')
const SCALES = Array.from({ length: 19 }, (_, i) => String(i))
const error = ref<string | null>(null)
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const create = useKuduCashMutation({
  mutationFn: (draft: SecurityDraftDto) => client.call('create_security', { draft, account: null }),
})

async function submit(): Promise<void> {
  if (create.isPending.value) return
  error.value = null
  // DOM-MONEY rule 1: a scale is a whole number from 0 to 18.
  const places = SCALES.indexOf(scale.value.trim())
  if (places < 0) {
    error.value = t('accounts.security.scale_invalid')
    return
  }
  try {
    const done = await create.mutateAsync({
      namespace: namespace.value.trim(),
      isin: null,
      symbol: symbol.value.trim(),
      name: name.value.trim(),
      scale: places,
    })
    await queryClient.invalidateQueries({ queryKey: queryKeys.commodities })
    emit('created', done.value.security)
  } catch (e) {
    error.value = presentError(
      KuduCashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
</script>

<template>
  <KDialog v-model:open="open" :title="t('accounts.security.title')">
    <form class="security-dialog" novalidate @submit.prevent="submit">
      <KField :label="t('accounts.security.namespace')">
        <KTextInput v-model="namespace" />
      </KField>
      <KField :label="t('accounts.security.symbol')">
        <KTextInput v-model="symbol" />
      </KField>
      <KField :label="t('accounts.security.name')">
        <KTextInput v-model="name" />
      </KField>
      <KField :label="t('accounts.security.scale')">
        <KTextInput v-model="scale" />
      </KField>
      <div aria-live="polite">
        <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
      </div>
      <footer class="security-dialog__footer">
        <KButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="create.isPending.value">
          {{ t('accounts.security.title') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.security-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.security-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
