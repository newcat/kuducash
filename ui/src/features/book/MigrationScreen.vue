<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KPending from '@/design-system/components/KPending.vue'
import { useToast } from '@/design-system/components/toast'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { broadcast } from '@/shell/tabs'
import { useRecentBooks } from '@/stores/recent'
import { useShellStore } from '@/stores/shell'
import { isBookProblem, problemMessage } from './problems'

/**
 * The migration screen (FEAT-BOOK-CREATE 5): the confirmation for upgrading a book's
 * format (UX-PRINCIPLES P5), as a full-window screen with alert-dialog semantics.
 */
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const platform = usePlatform()
const shell = useShellStore()
const recent = useRecentBooks()
const toast = useToast()
const desktop = platform.mode === 'desktop'

const state = computed(() => (shell.state.kind === 'migration' ? shell.state : null))
const pending = ref(false)
/** The backup's path after a failed upgrade (relative to the books folder in web mode). */
const failedBackup = ref<string | null>(null)
const error = ref<string | null>(null)
const cancelButton = useTemplateRef<InstanceType<typeof KButton>>('cancel')
const id = useId()
const ids = { text: `${id}-text` }

const translate = (k: string, p?: Record<string, string>) => t(k, p ?? {})

async function upgrade(): Promise<void> {
  const s = state.value
  if (!s || pending.value) return
  pending.value = true
  error.value = null
  failedBackup.value = null
  try {
    const r = await client.call('migrate_book', {})
    if (r.kind === 'opened') {
      if (s.target.mode === 'desktop') recent.touch(s.target.path, r.book.name)
      shell.opened(
        r.book,
        s.target.mode === 'desktop' ? { ...s.target, name: r.book.name } : s.target,
      )
      if (s.target.mode === 'web') broadcast({ type: 'unlocked' })
    } else if (r.kind === 'failed') {
      failedBackup.value = r.backup
    } else if (isBookProblem(r.result)) {
      error.value = problemMessage(r.result, translate)
    }
  } catch (e) {
    error.value = presentError(KuduCashError.from(e), translate, (k) => i18n.te(k)).message
  } finally {
    pending.value = false
  }
}

async function cancel(): Promise<void> {
  try {
    await client.call('cancel_migration', {})
  } catch {
    // Nothing was changed either way; the start screen is the way on.
  }
  shell.toStart()
}

/** Technical details for a bug report, without any book data (FEAT-BOOK-CREATE-AC16). */
function details(): string {
  const s = state.value
  return [
    'Error: storage.migration_failed',
    `Book format: ${s?.formatVersion === undefined ? 'unknown' : String(s.formatVersion)}`,
    `KuduCash: ${__KUDUCASH_VERSION__}`,
    `Platform: ${platform.mode} (${navigator.userAgent})`,
  ].join('\n')
}

async function copyDetails(): Promise<void> {
  try {
    await navigator.clipboard.writeText(details())
    toast.show({ text: t('migration.copied') })
  } catch {
    toast.show({ text: t('error.clipboard.failed'), tone: 'danger' })
  }
}

onMounted(async () => {
  await nextTick()
  // Cancel is the safe choice and has initial focus (FEAT-BOOK-CREATE 5.2).
  ;(cancelButton.value?.$el as HTMLElement | undefined)?.focus()
})
</script>

<template>
  <section
    class="migration"
    role="alertdialog"
    :aria-label="t('migration.title')"
    :aria-describedby="ids.text"
  >
    <ViewHeader :title="t('migration.title')" />
    <div :id="ids.text" class="migration__text">
      <p>{{ t('migration.older') }}</p>
      <i18n-t keypath="migration.backup" tag="p" scope="global">
        <template #file>
          <strong>{{ state?.backupFileName }}</strong>
        </template>
      </i18n-t>
      <p>{{ t('migration.warning') }}</p>
    </div>
    <KPending v-if="pending" />
    <div aria-live="polite">
      <KInlineMessage v-if="failedBackup" tone="danger">
        {{ t('migration.failed', { path: failedBackup }) }}
        <template #action>
          <div class="migration__failure-actions">
            <KButton v-if="desktop" @click="platform.showInFolder(failedBackup)">{{
              t('migration.show_in_folder')
            }}</KButton>
            <KButton @click="copyDetails">{{ t('migration.copy_details') }}</KButton>
          </div>
        </template>
      </KInlineMessage>
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
    </div>
    <div class="migration__actions">
      <KButton variant="danger" :pending="pending" @click="upgrade">{{
        t('migration.upgrade')
      }}</KButton>
      <KButton ref="cancel" :disabled="pending" @click="cancel">{{
        t('migration.cancel')
      }}</KButton>
    </div>
  </section>
</template>

<style scoped>
.migration {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
  max-inline-size: var(--k-measure);
  margin-inline: auto;
}
.migration__text p {
  margin: 0 0 var(--k-space-3);
}
.migration__actions,
.migration__failure-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
