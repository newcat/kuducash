<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import OCheckbox from '@/design-system/components/OCheckbox.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import { useToast } from '@/design-system/components/toast'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { usePlatform } from '@/platform/platform'
import RecoveryKeyPrintout from './RecoveryKeyPrintout.vue'
import { printoutLines, printoutText, spellRecoveryKey, todayText } from './recovery-key'

/**
 * "Save your recovery key" (FEAT-BOOK-ENCRYPTION 4), shared by the setup flow and the
 * protection dialogs. The key is a prop held by the caller's local state only (decision 7).
 */
const props = defineProps<{
  recoveryKey: string
  bookName: string
  /** Inside a dialog, whose title already says it. */
  hideTitle?: boolean
}>()
const emit = defineEmits<{ done: []; skipped: [] }>()
const { t } = useI18n()
const platform = usePlatform()
const toast = useToast()
const ctx = useFormat()

const saved = ref(false)
const skipping = ref(false)
const today = todayText()
const groups = computed(() => props.recoveryKey.split('-'))
const lines = computed(() => [groups.value.slice(0, 7), groups.value.slice(7)])

async function copy(): Promise<void> {
  try {
    const how = await platform.copySecret(props.recoveryKey)
    toast.show({
      text: t(how === 'clears' ? 'protection.step.copied_clears' : 'protection.step.copied_manual'),
      tone: 'success',
    })
  } catch {
    toast.show({ text: t('error.clipboard.failed'), tone: 'danger' })
  }
}

async function save(): Promise<void> {
  const text = printoutText(
    printoutLines(
      (key, params) => t(key, params ?? {}),
      props.bookName,
      formatDate(today, ctx.value, 'long'),
      props.recoveryKey,
    ),
  )
  try {
    await platform.saveTextFile(t('protection.step.file_name', { book: props.bookName }), text)
  } catch {
    toast.show({ text: t('protection.step.not_saved'), tone: 'danger' })
  }
}
</script>

<template>
  <section class="recovery-step">
    <h2 v-if="!hideTitle" class="recovery-step__title">{{ t('protection.step.title') }}</h2>
    <template v-if="!skipping">
      <p class="recovery-step__text">{{ t('protection.step.text') }}</p>
      <p class="recovery-step__key">
        <span class="o-visually-hidden">{{
          t('protection.step.key_label', { key: spellRecoveryKey(recoveryKey) })
        }}</span>
        <span aria-hidden="true">
          <!-- The first line ends with a hyphen, so a copied selection is still one key. -->
          <span v-for="(line, i) in lines" :key="i" class="recovery-step__line"
            >{{ line.join('-') }}<template v-if="i === 0">-</template></span
          >
        </span>
      </p>
      <div class="recovery-step__actions">
        <OButton @click="copy">{{ t('protection.step.copy') }}</OButton>
        <OButton @click="platform.print()">{{ t('protection.step.print') }}</OButton>
        <OButton @click="save">{{ t('protection.step.save') }}</OButton>
      </div>
      <OCheckbox v-model="saved" :label="t('protection.step.saved')" />
      <div class="recovery-step__actions">
        <OButton variant="primary" :disabled="!saved" @click="emit('done')">{{
          t('protection.step.continue')
        }}</OButton>
        <OButton variant="ghost" @click="skipping = true">{{ t('protection.step.skip') }}</OButton>
      </div>
    </template>
    <template v-else>
      <OInlineMessage tone="warning">{{ t('protection.step.skip_warning') }}</OInlineMessage>
      <div class="recovery-step__actions">
        <OButton @click="emit('skipped')">{{ t('protection.step.skip_anyway') }}</OButton>
        <OButton @click="skipping = false">{{ t('protection.step.back') }}</OButton>
      </div>
    </template>
    <RecoveryKeyPrintout :recovery-key="recoveryKey" :book-name="bookName" :date="today" />
  </section>
</template>

<style scoped>
.recovery-step {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.recovery-step__title {
  margin: 0;
  font-size: var(--o-text-lg);
}
.recovery-step__text {
  margin: 0;
}
.recovery-step__key {
  margin: 0;
  padding: var(--o-space-4);
  border: 1px solid var(--o-color-border-subtle);
  border-radius: var(--o-radius-md);
  font-family: var(--o-font-mono);
  font-size: var(--o-text-lg);
  user-select: all;
}
.recovery-step__line {
  display: block;
}
.recovery-step__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
