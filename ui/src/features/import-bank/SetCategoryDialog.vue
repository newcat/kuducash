<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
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
  <KDialog v-model:open="open" :title="t('import_bank.set_category.title', { n: String(count) })">
    <form
      class="set-category"
      novalidate
      @submit.prevent="chosen !== null && emit('apply', chosen)"
    >
      <KField :label="t('import_bank.set_category.label')">
        <KCombobox
          v-model="chosen"
          :options="options"
          :label="t('import_bank.set_category.label')"
          :create="create"
          @create="(id, q) => emit('create', id, q)"
        />
      </KField>
      <footer class="set-category__footer">
        <KButton @click="emit('close')">{{ t('import_bank.target.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="chosen === null">{{
          t('import_bank.set_category.apply')
        }}</KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.set-category {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.set-category__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
