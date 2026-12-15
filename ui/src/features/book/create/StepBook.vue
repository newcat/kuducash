<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useTemplateRef, watch, onBeforeUnmount } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KField from '@/design-system/components/KField.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import { usePlatform } from '@/platform/platform'
import { usePrefsStore } from '@/stores/prefs'
import { debounce } from '@/lib/debounce'
import { currencyOptions } from './currencies'

/** Step 1, "Your book" (FEAT-BOOK-CREATE 2): name, main currency and, on desktop, the folder. */
const name = defineModel<string>('name', { required: true })
const currency = defineModel<string | null>('currency', { required: true })
const folder = defineModel<string>('folder', { required: true })
/** The file name the book would get now, from `preview_book_file` (desktop). */
const fileName = defineModel<string | null>('fileName', { required: true })
const emit = defineEmits<{ continue: [] }>()

const { t } = useI18n()
const client = useClient()
const platform = usePlatform()
const prefs = usePrefsStore()
const desktop = platform.mode === 'desktop'
const options = computed(() => currencyOptions(prefs.language))

const MAX_NAME = 200
const nameError = ref<string | null>(null)
const currencyError = ref<string | null>(null)
const form = useTemplateRef<HTMLFormElement>('form')

let previewSeq = 0
function preview(): void {
  if (!desktop) return
  requestPreview.cancel()
  const trimmed = name.value.trim()
  if (trimmed === '' || folder.value === '') {
    fileName.value = null
    return
  }
  requestPreview(++previewSeq, trimmed)
}
const requestPreview = debounce((seq: number, trimmed: string) => {
  client
    .call('preview_book_file', { folder: folder.value, name: trimmed }, { background: true })
    .then((r) => {
      if (seq === previewSeq) fileName.value = r.file_name
    })
    .catch(() => {
      // Without a preview the step still works; creation names the file itself.
      if (seq === previewSeq) fileName.value = null
    })
}, 150)
watch([name, folder], preview)
onBeforeUnmount(() => {
  requestPreview.cancel()
})

async function changeFolder(): Promise<void> {
  const chosen = await platform.chooseFolder(folder.value)
  if (chosen !== null) folder.value = chosen
}

function submit(): void {
  // Characters as the core counts them: code points (DOM-BOOK rule 1).
  const length = Array.from(name.value.trim()).length
  nameError.value = length === 0 || length > MAX_NAME ? t('setup.book.name_invalid') : null
  currencyError.value = currency.value === null ? t('setup.book.currency_missing') : null
  if (nameError.value || currencyError.value) {
    form.value?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
    return
  }
  emit('continue')
}

onMounted(async () => {
  await nextTick()
  form.value?.querySelector<HTMLInputElement>('input')?.focus()
  if (desktop && folder.value === '') {
    try {
      folder.value = (await client.call('create_defaults', {}, { background: true })).folder
    } catch {
      // The user can still choose a folder.
    }
  }
  preview()
})
</script>

<template>
  <form ref="form" class="setup-step" novalidate @submit.prevent="submit">
    <KField :label="t('setup.book.name')" v-bind="nameError ? { error: nameError } : {}">
      <KTextInput v-model="name" />
    </KField>
    <KField
      :label="t('setup.book.currency')"
      :hint="t('setup.book.currency_hint')"
      v-bind="currencyError ? { error: currencyError } : {}"
    >
      <KCombobox v-model="currency" :options="options" :label="t('setup.book.currency')" />
    </KField>
    <div v-if="desktop" class="setup-step__location">
      <KField :label="t('setup.book.location')">
        <div class="setup-step__row">
          <output class="setup-step__path" :aria-label="t('setup.book.location')">{{
            folder
          }}</output>
          <KButton @click="changeFolder">{{ t('setup.book.change') }}</KButton>
        </div>
      </KField>
      <p v-if="fileName" class="setup-step__hint">
        {{ t('setup.book.saved_as', { file: fileName }) }}
      </p>
    </div>
    <slot name="actions" />
  </form>
</template>

<style scoped>
.setup-step,
.setup-step__location {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.setup-step__row {
  display: flex;
  gap: var(--k-space-3);
  align-items: center;
}
.setup-step__path {
  flex: 1;
  overflow-wrap: anywhere;
}
.setup-step__hint {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
</style>
