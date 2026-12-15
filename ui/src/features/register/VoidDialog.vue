<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'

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
  <KDialog :open="open" :title="t('register.void.title')" @update:open="onOpen">
    <form class="void-dialog" novalidate @submit.prevent="submit">
      <KField :label="t('register.void.reason')">
        <KTextInput v-model="reason" />
      </KField>
      <footer class="void-dialog__footer">
        <KButton @click="emit('close')">{{ t('register.void.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :disabled="!ready">
          {{ t('register.void.submit') }}
        </KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.void-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.void-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
