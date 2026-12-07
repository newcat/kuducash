<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'

/** Void… (FEAT-REGISTER 10.7): a reason is required (DOM-TRANSACTION rule 13). */
const emit = defineEmits<{ confirm: [reason: string]; close: [] }>()
const { t } = useI18n()
const open = ref(true)
const reason = ref('')
const ready = computed(() => reason.value.trim() !== '')

function submit() {
  if (ready.value) emit('confirm', reason.value.trim())
}
function onOpen(value: boolean) {
  open.value = value
  if (!value) emit('close')
}
</script>

<template>
  <ODialog :open="open" :title="t('register.void.title')" @update:open="onOpen">
    <form class="void-dialog" novalidate @submit.prevent="submit">
      <OField :label="t('register.void.reason')">
        <OTextInput v-model="reason" />
      </OField>
      <footer class="void-dialog__footer">
        <OButton @click="emit('close')">{{ t('register.void.cancel') }}</OButton>
        <OButton variant="primary" type="submit" :disabled="!ready">
          {{ t('register.void.submit') }}
        </OButton>
      </footer>
    </form>
  </ODialog>
</template>

<style scoped>
.void-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.void-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--o-space-3);
}
</style>
