<script setup lang="ts">
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { OcashError } from '@/api/errors'
import type { CommodityDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { queryKeys, useOcashMutation } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'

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
const create = useOcashMutation({
  mutationFn: (draft: { namespace: string; symbol: string; name: string; scale: number }) =>
    client.call('create_security', { draft }),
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
      symbol: symbol.value.trim(),
      name: name.value.trim(),
      scale: places,
    })
    await queryClient.invalidateQueries({ queryKey: queryKeys.commodities })
    emit('created', done.value)
  } catch (e) {
    error.value = presentError(
      OcashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
</script>

<template>
  <ODialog v-model:open="open" :title="t('accounts.security.title')">
    <form class="security-dialog" novalidate @submit.prevent="submit">
      <OField :label="t('accounts.security.namespace')">
        <OTextInput v-model="namespace" />
      </OField>
      <OField :label="t('accounts.security.symbol')">
        <OTextInput v-model="symbol" />
      </OField>
      <OField :label="t('accounts.security.name')">
        <OTextInput v-model="name" />
      </OField>
      <OField :label="t('accounts.security.scale')">
        <OTextInput v-model="scale" />
      </OField>
      <div aria-live="polite">
        <OInlineMessage v-if="error" tone="danger">{{ error }}</OInlineMessage>
      </div>
      <footer class="security-dialog__footer">
        <OButton @click="emit('close')">{{ t('accounts.dialog.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :pending="create.isPending.value">
          {{ t('accounts.security.title') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.security-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.security-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
