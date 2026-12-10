<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import type { ComboAction, ComboOption } from '@/design-system/components/menu'

/** Set category… (FEAT-IMPORT-BANK 5.4): one category for every selected New line. */
defineProps<{
  options: readonly ComboOption<string>[]
  count: number
  create: (query: string) => readonly ComboAction[]
}>()
const emit = defineEmits<{
  apply: [category: string]
  create: [action: string, query: string]
  close: []
}>()
const { t } = useI18n()
const open = computed({
  get: () => true,
  set: (v: boolean) => {
    if (!v) emit('close')
  },
})
const chosen = ref<string | null>(null)
</script>

<template>
  <ODialog v-model:open="open" :title="t('import_bank.set_category.title', { n: String(count) })">
    <form
      class="set-category"
      novalidate
      @submit.prevent="chosen !== null && emit('apply', chosen)"
    >
      <OField :label="t('import_bank.set_category.label')">
        <OCombobox
          v-model="chosen"
          :options="options"
          :label="t('import_bank.set_category.label')"
          :create="create"
          @create="(id, q) => emit('create', id, q)"
        />
      </OField>
      <footer class="set-category__footer">
        <OButton @click="emit('close')">{{ t('import_bank.target.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :disabled="chosen === null">{{
          t('import_bank.set_category.apply')
        }}</OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.set-category {
  display: flex;
  flex-direction: column;
  gap: var(--o-gap-stack);
}
.set-category__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
