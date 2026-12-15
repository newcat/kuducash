<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'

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
  <KDialog :open="open" :title="t('register.go_to_date.title')" @update:open="onOpen">
    <form class="go-to-date" novalidate @submit.prevent="submit">
      <KField :label="t('register.go_to_date.date')">
        <KDateInput v-model="date" :label="t('register.go_to_date.date')" />
      </KField>
      <footer class="go-to-date__footer">
        <KButton @click="emit('close')">{{ t('register.go_to_date.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="date === null">
          {{ t('register.go_to_date.submit') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.go-to-date {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.go-to-date__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
