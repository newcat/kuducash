<script setup lang="ts">
import { Eye, EyeOff } from '@lucide/vue'
import { computed, nextTick, onMounted, ref, useId, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { KeyInput, ServerInfoDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KButton from '@/design-system/components/KButton.vue'
import KCheckbox from '@/design-system/components/KCheckbox.vue'
import KFieldError from '@/design-system/components/KFieldError.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import { isBookProblem, problemMessage } from '@/features/book/problems'
import RecoveryKeyField from '@/features/protection/RecoveryKeyField.vue'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { broadcast } from '@/shell/tabs'
import { usePrefsStore } from '@/stores/prefs'
import { useRecentBooks } from '@/stores/recent'
import { storedWebFile, useShellStore, type BookTarget } from '@/stores/shell'
import { parseCount } from '@/i18n/parse/count'
import { useCountdown } from './countdown'
import { statusMessage } from './status'

/**
 * The unlock screen (FEAT-UNLOCK 2): one book, its passphrase or recovery key, and why it's
 * locked. The secret lives only in the input and is cleared as soon as it's sent
 * (NFR-SECURITY 7.2).
 */
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const platform = usePlatform()
const shell = useShellStore()
const prefs = usePrefsStore()
const recent = useRecentBooks()
const route = useRoute()
const router = useRouter()
const desktop = platform.mode === 'desktop'

/** The book: the shell's target, else (web) the file chosen on the start screen. */
const target = computed<BookTarget | null>(() => {
  if (shell.state.kind === 'unlock' && shell.state.target) return shell.state.target
  if (desktop) return null
  const file = typeof route.query.file === 'string' ? route.query.file : storedWebFile()
  return file ? { mode: 'web', file } : null
})
const reason = computed(() => (shell.state.kind === 'unlock' ? shell.state.reason : null))
const baseName = (path: string) => path.split(/[\\/]/).pop() ?? path
const bookLabel = computed(() => {
  const tg = target.value
  if (!tg) return ''
  // Web mode always names the file (DOM-BOOK rule 22).
  if (tg.mode === 'web') return tg.file
  return tg.name ?? recent.nameOf(tg.path) ?? baseName(tg.path)
})

const server = ref<ServerInfoDto | null>(null)
const keychainAvailable = ref(true)
const status = computed(() =>
  statusMessage(
    reason.value,
    {
      idleMinutes: desktop
        ? prefs.prefs.lockAfterMinutes
        : (server.value?.idle_timeout_minutes ?? 15),
      maxHours: server.value?.session_max_hours ?? 1,
    },
    (key, params, plural) =>
      plural === undefined ? t(key, params ?? {}) : t(key, params ?? {}, plural),
  ),
)

type Mode = 'keychain' | 'passphrase' | 'recovery'
const mode = ref<Mode>(
  shell.state.kind === 'unlock' && shell.state.remembered ? 'keychain' : 'passphrase',
)
const shown = ref(false)
const capsLock = ref(false)
const remember = ref(false)
const recoveryValid = ref(false)
const filled = ref(false)
const pending = ref(false)
const error = ref<string | null>(null)
const insecure = ref(false)
const retryAfter = ref<number | null>(null)
const countdown = useCountdown(retryAfter)

const passphrase = useTemplateRef<HTMLInputElement>('passphrase')
/** The recovery-key field's exposed methods. */
interface KeyField {
  value(): string
  clear(): void
  focus(): void
}
const recoveryField = useTemplateRef<KeyField>('recoveryField')
const id = useId()
const ids = { field: `${id}-passphrase`, caps: `${id}-caps`, error: `${id}-error` }

const canSubmit = computed(
  () =>
    !pending.value &&
    !countdown.running.value &&
    (mode.value === 'keychain' ||
      (mode.value === 'passphrase' && filled.value) ||
      (mode.value === 'recovery' && recoveryValid.value)),
)

function onKey(e: KeyboardEvent): void {
  capsLock.value = e.getModifierState('CapsLock')
}

async function focusField(): Promise<void> {
  await nextTick()
  if (mode.value === 'recovery') recoveryField.value?.focus()
  else passphrase.value?.focus()
}

function switchMode(next: Mode): void {
  mode.value = next
  error.value = null
  filled.value = false
  void focusField()
}

/** Takes the key out of the field and empties it at once (NFR-SECURITY 7.2). */
function takeKey(): KeyInput | null {
  if (mode.value === 'passphrase') {
    const text = passphrase.value?.value ?? ''
    if (passphrase.value) passphrase.value.value = ''
    filled.value = false
    return { kind: 'passphrase', passphrase: text }
  }
  if (mode.value === 'recovery') {
    const text = recoveryField.value?.value() ?? ''
    recoveryField.value?.clear()
    return { kind: 'recovery_key', recovery_key: text }
  }
  return null
}

const translate = (key: string, params?: Record<string, string>) => t(key, params ?? {})

async function unlock(): Promise<void> {
  const tg = target.value
  if (!canSubmit.value || !tg) return
  pending.value = true
  error.value = null
  const usedRecovery = mode.value === 'recovery'
  const key = takeKey()
  try {
    if (tg.mode === 'desktop') {
      const { result, remembered_key_failed } = await client.call('open_book', {
        path: tg.path,
        key,
        remember: desktop && remember.value,
      })
      if (result.kind === 'opened') {
        recent.touch(tg.path, result.book.name)
        shell.opened(
          result.book,
          { ...tg, name: result.book.name },
          { recoveryUnlock: usedRecovery },
        )
      } else if (result.kind === 'needs_migration') {
        shell.migrationFor(tg, result.backup_file_name, result.format_version)
      } else if (result.kind === 'needs_key') {
        // The keychain's key no longer works (FEAT-UNLOCK 4.3).
        shell.unlockFor(tg, { reason: remembered_key_failed ? 'remembered_failed' : null })
        switchMode('passphrase')
      } else if (isBookProblem(result)) {
        error.value = problemMessage(result, translate, usedRecovery)
      }
    } else {
      const result = await client.call('unlock', { file_name: tg.file, key: key ?? emptyKey() })
      if (result.kind === 'unlocked') {
        shell.opened(result.book, tg, {
          recoveryUnlock: usedRecovery,
          failedAttempts: result.failed_attempts,
        })
        broadcast({ type: 'unlocked' })
      } else if (result.kind === 'needs_migration') {
        shell.migrationFor(tg, result.backup_file_name, result.format_version)
      } else if (isBookProblem(result)) {
        error.value = problemMessage(result, translate, usedRecovery)
      }
    }
  } catch (e) {
    const err = KuduCashError.from(e)
    if (err.code === 'unlock.too_many_attempts') {
      retryAfter.value = parseCount(err.params.retry_after_seconds, 1)
    } else if (err.code === 'unlock.insecure_http') {
      insecure.value = true
    } else {
      error.value = presentError(err, translate, (k) => i18n.te(k)).message
    }
  } finally {
    pending.value = false
  }
  if (error.value) void focusField()
}

function emptyKey(): KeyInput {
  return { kind: 'passphrase', passphrase: '' }
}

function anotherBook(): void {
  shell.toStart()
  void router.push('/start')
}

onMounted(async () => {
  void focusField()
  // Without a book to unlock there's nothing to do here; an open book is routed on by the shell.
  if (!target.value) {
    if (shell.state.kind !== 'open') {
      // A deep link in a brand-new web tab: the start screen keeps where it was going and
      // hands it on to the book opened there (UX-APP-SHELL 4.3).
      const next = route.query.next
      // A fresh start state would make the shell route to a bare /start.
      if (shell.state.kind !== 'start') shell.toStart()
      void router.push(typeof next === 'string' ? { path: '/start', query: { next } } : '/start')
    }
    return
  }
  try {
    if (desktop) {
      keychainAvailable.value = (
        await client.call('keychain_available', {}, { background: true })
      ).available
    } else {
      server.value = await client.call('server_info', {}, { background: true })
      insecure.value = !server.value.unlock_allowed
    }
  } catch {
    // Without the details the form still works; the server checks everything again.
  }
})
</script>

<template>
  <section class="unlock">
    <ViewHeader :title="t('unlock.title', { book: bookLabel })" />
    <KInlineMessage v-if="status" tone="info">{{ status }}</KInlineMessage>
    <KInlineMessage v-if="insecure" tone="danger">{{
      t('error.unlock.insecure_http')
    }}</KInlineMessage>
    <form v-else class="unlock__form" novalidate @submit.prevent="unlock">
      <div v-if="mode === 'passphrase'" class="unlock__field">
        <label class="unlock__label" :for="ids.field">{{ t('unlock.passphrase') }}</label>
        <div class="unlock__row">
          <input
            :id="ids.field"
            ref="passphrase"
            class="unlock__input"
            :type="shown ? 'text' : 'password'"
            autocomplete="current-password"
            spellcheck="false"
            :readonly="pending"
            :aria-invalid="error ? 'true' : undefined"
            :aria-describedby="
              [capsLock ? ids.caps : '', error ? ids.error : ''].join(' ').trim() || undefined
            "
            @input="filled = (passphrase?.value ?? '') !== ''"
            @keydown="onKey"
            @keyup="onKey"
          />
          <KIconButton
            :label="shown ? t('protection.passphrase.hide') : t('protection.passphrase.show')"
            :icon="shown ? EyeOff : Eye"
            :aria-pressed="shown ? 'true' : 'false'"
            @click="shown = !shown"
          />
        </div>
        <p v-if="capsLock" :id="ids.caps" class="unlock__hint">{{ t('unlock.caps_lock') }}</p>
      </div>
      <RecoveryKeyField
        v-else-if="mode === 'recovery'"
        ref="recoveryField"
        v-model:valid="recoveryValid"
        :readonly="pending"
        @submit="unlock"
      />
      <div aria-live="polite">
        <KFieldError v-if="error" :id="ids.error" silent>{{ error }}</KFieldError>
        <KFieldError v-if="countdown.running.value" silent>{{
          t('unlock.too_many', { time: countdown.text.value })
        }}</KFieldError>
      </div>
      <template v-if="desktop && mode !== 'keychain'">
        <KCheckbox
          v-model="remember"
          :label="t('unlock.remember')"
          :disabled="!keychainAvailable"
        />
        <p v-if="!keychainAvailable" class="unlock__hint">{{ t('unlock.no_keychain') }}</p>
      </template>
      <div class="unlock__actions">
        <KButton
          type="submit"
          variant="primary"
          :pending="pending"
          :disabled="!canSubmit && !pending"
          >{{ t('unlock.submit') }}</KButton
        >
        <KButton v-if="mode === 'passphrase'" variant="ghost" @click="switchMode('recovery')">{{
          t('unlock.use_recovery')
        }}</KButton>
        <KButton v-else variant="ghost" @click="switchMode('passphrase')">{{
          t('unlock.use_passphrase')
        }}</KButton>
      </div>
    </form>
    <div class="unlock__other">
      <KButton variant="ghost" @click="anotherBook">{{
        desktop ? t('unlock.open_another') : t('unlock.choose_another')
      }}</KButton>
    </div>
  </section>
</template>

<style scoped>
.unlock {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
  max-inline-size: var(--k-measure);
  margin-inline: auto;
}
.unlock__form,
.unlock__field {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.unlock__label {
  font-weight: var(--k-weight-semibold);
}
.unlock__row {
  display: flex;
  gap: var(--k-space-2);
  align-items: center;
}
.unlock__input {
  box-sizing: border-box;
  flex: 1;
  block-size: var(--k-control-height);
  padding-inline: var(--k-control-padding-x);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
  color: var(--k-color-text);
  font: inherit;
  font-size: var(--k-text-body);
}
.unlock__input[aria-invalid='true'] {
  border-color: var(--k-color-danger);
}
.unlock__hint {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.unlock__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
</style>
