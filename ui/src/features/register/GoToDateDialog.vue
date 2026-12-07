<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import ODateInput from '@/design-system/components/ODateInput.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'

/** "Go to date…" (FEAT-REGISTER 11.1): one date; the register scrolls to that position. */
const props = defineProps<{ initial: DateText }>()
const emit = defineEmits<{ go: [date: DateText]; close: [] }>()
const { t } = useI18n()
const open = ref(true)
const date = ref<DateText | null>(props.initial)

function submit() {
  if (date.value === null) return
  emit('go', date.value)
}
function onOpen(value: boolean) {
  open.value = value
  if (!value) emit('close')
}
</script>

<template>
  <ODialog :open="open" :title="t('register.go_to_date.title')" @update:open="onOpen">
    <form class="go-to-date" novalidate @submit.prevent="submit">
      <OField :label="t('register.go_to_date.date')">
        <ODateInput v-model="date" :label="t('register.go_to_date.date')" />
      </OField>
      <footer class="go-to-date__footer">
        <OButton @click="emit('close')">{{ t('register.go_to_date.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :disabled="date === null">
          {{ t('register.go_to_date.submit') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.go-to-date {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.go-to-date__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
