<script setup lang="ts">
import { computed, onMounted, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { CreateBookDto, ProtectionDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KCheckbox from '@/design-system/components/KCheckbox.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import KPassphraseFields from '@/features/protection/KPassphraseFields.vue'
import { usePlatform } from '@/platform/platform'

/**
 * Step 2, "Protection" (FEAT-BOOK-CREATE 2): creates the book. The passphrase lives only
 * in its inputs and is cleared the moment it's sent (NFR-SECURITY 7.2).
 */
const props = defineProps<{
  name: string
  currency: string
  /** Desktop: the chosen folder. */
  folder: string
  fileName: string
  /**
   * Hands the choice over instead of creating the book (the GnuCash import, which runs
   * it in its own progress view). The passphrase is cleared from the inputs first.
   */
  submit?: (protection: ProtectionDto, remember: boolean) => void
  /** A message from the caller's last attempt (e.g. a cancelled import). */
  error?: string | null
}>()
const emit = defineEmits<{ created: [book: CreateBookDto, remembered: boolean] }>()

const i18n = useI18n()
const { t } = i18n
const client = useClient()
const platform = usePlatform()
const desktop = platform.mode === 'desktop'

type Choice = 'passphrase' | 'none'
const choice = ref<Choice>('passphrase')
const options = computed(() => [
  {
    value: 'passphrase' as const,
    label: t('setup.protection.protect'),
    description: t('setup.protection.protect_text'),
  },
  // Web books must be protected (ADR 0010).
  ...(desktop
    ? [
        {
          value: 'none' as const,
          label: t('setup.protection.none'),
          description: t('setup.protection.none_text'),
        },
      ]
    : []),
])
const valid = ref(false)
const remember = ref(false)
const keychainAvailable = ref(true)
const pending = ref(false)
const error = ref<string | null>(props.error ?? null)
/** The passphrase fields' exposed methods. */
interface PassphraseFields {
  ready(): Promise<boolean>
  value(): string
  clear(): void
  showErrors(): void
  focus(): void
}
const fields = useTemplateRef<PassphraseFields>('fields')

async function create(): Promise<void> {
  if (pending.value) return
  const protect = choice.value === 'passphrase'
  pending.value = true
  if (protect && !((await fields.value?.ready()) ?? false)) {
    pending.value = false
    fields.value?.showErrors()
    fields.value?.focus()
    return
  }
  error.value = null
  const passphrase = protect ? (fields.value?.value() ?? '') : ''
  fields.value?.clear()
  const remembered = desktop && protect && remember.value
  if (props.submit) {
    pending.value = false
    props.submit(protect ? { kind: 'passphrase', passphrase } : { kind: 'none' }, remembered)
    return
  }
  try {
    const book = await client.call('create_book', {
      folder: desktop ? props.folder : null,
      name: props.name,
      default_currency: props.currency,
      protection: protect ? { kind: 'passphrase', passphrase } : { kind: 'none' },
      remember: remembered,
    })
    emit('created', book, remembered)
  } catch (e) {
    error.value = presentError(
      KuduCashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
    pending.value = false
  }
}

onMounted(async () => {
  if (!desktop) return
  try {
    keychainAvailable.value = (
      await client.call('keychain_available', {}, { background: true })
    ).available
  } catch {
    keychainAvailable.value = false
  }
})
</script>

<template>
  <form class="setup-step" novalidate @submit.prevent="create">
    <KRadioGroup v-model="choice" :options="options" :label="t('setup.steps.protection')" />
    <template v-if="choice === 'passphrase'">
      <KPassphraseFields
        ref="fields"
        v-model:valid="valid"
        :book-name="name"
        :file-name="fileName"
      />
      <template v-if="desktop">
        <KCheckbox
          v-model="remember"
          :label="t('unlock.remember')"
          :disabled="!keychainAvailable"
        />
        <p v-if="!keychainAvailable" class="setup-step__hint">{{ t('unlock.no_keychain') }}</p>
      </template>
    </template>
    <div aria-live="polite">
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
    </div>
    <slot name="actions" :pending="pending" />
  </form>
</template>

<style scoped>
.setup-step {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.setup-step__hint {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
</style>
