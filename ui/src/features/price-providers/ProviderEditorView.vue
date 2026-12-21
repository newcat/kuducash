<script setup lang="ts">
import { Ellipsis } from '@lucide/vue'
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { KuduCashError } from '@/api/errors'
import KButton from '@/design-system/components/KButton.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KField from '@/design-system/components/KField.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTextarea from '@/design-system/components/KTextarea.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import type { MenuItem } from '@/design-system/components/menu'
import { useToast } from '@/design-system/components/toast'
import type { MessageKey } from '@/i18n/msg'
import { useFailureReport } from '@/shell/session'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { useDraftsStore } from '@/stores/drafts'
import DeleteProviderDialog from './DeleteProviderDialog.vue'
import {
  canApprove,
  canRunTest,
  draftOf,
  EDITOR_PATH,
  EMPTY_DRAFT,
  hostErrors,
  isDirty,
  isEditorDraft,
  wholeNumber,
  toDto,
  type EditorDraft,
} from './editor'
import { useProvider, useProviderMutations } from './queries'

/** Create or edit one price provider (FEAT-PRICE-PROVIDERS 3). */
const i18n = useI18n()
const { t } = i18n
const route = useRoute()
const router = useRouter()
const toast = useToast()
const report = useFailureReport()
const connection = useConnectionStore()
const drafts = useDraftsStore()
const mutations = useProviderMutations()

const providerId = computed(() =>
  typeof route.params.providerId === 'string' ? route.params.providerId : null,
)
const isNew = providerId.value === null
const provider = useProvider(providerId)
const notFound = computed(
  () =>
    provider.error.value instanceof KuduCashError &&
    provider.error.value.code === 'provider.not_found',
)

// Unsaved changes are kept as a draft for the session while they exist, so leaving, coming
// back and locking all see them (UX-APP-SHELL 4.6, 4.7). Memory only: a script may hold a key.
const draftRoute = route.path
const kept = drafts.get(draftRoute)?.data
const restored = isEditorDraft(kept)
const draft = reactive<EditorDraft>(
  restored ? { ...kept } : { ...EMPTY_DRAFT, source: isNew ? EMPTY_DRAFT.source : '' },
)
let initialised = restored || isNew
watch(
  () => provider.data.value,
  (p, old) => {
    if (!p) return
    const next = draftOf(p)
    if (!initialised) {
      Object.assign(draft, next)
      initialised = true
    } else if (old && !isDirty(draft, draftOf(old))) {
      Object.assign(draft, next)
    }
  },
  { immediate: true },
)
const ready = computed(() => isNew || provider.data.value !== undefined)
const baseline = computed<EditorDraft>(() =>
  provider.data.value ? draftOf(provider.data.value) : { ...EMPTY_DRAFT },
)
const dirty = computed(() => ready.value && isDirty(draft, baseline.value))

let keeping = true
function keepDraft(): void {
  if (!ready.value || !keeping) return
  if (dirty.value) {
    drafts.put({ route: draftRoute, accountId: null, accountName: null, data: { ...draft } })
  } else {
    drafts.discard(draftRoute)
  }
}
watch([draft, ready, baseline], keepDraft, { deep: true, immediate: true })
onBeforeUnmount(keepDraft)

// --- Errors (P8) ---
const nameError = ref('')
const hostsError = ref('')
const sourceError = ref('')
const syntax = ref<{ line: number; message: string } | null>(null)
const hostLines = ref(new Map<number, MessageKey>())
const hostsText = computed(() =>
  [
    ...[...hostLines.value].map(([i, key]) =>
      t('price_providers.editor.syntax', { line: String(i + 1), message: t(key) }),
    ),
    hostsError.value,
  ]
    .filter((s) => s !== '')
    .join(' '),
)
function clearErrors(): void {
  nameError.value = hostsError.value = sourceError.value = ''
  syntax.value = null
  hostLines.value = new Map()
}
watch(
  () => draft.source,
  () => {
    syntax.value = null
    sourceError.value = ''
  },
)
watch(
  () => draft.name,
  () => {
    nameError.value = ''
  },
)
watch(
  () => draft.hosts,
  () => {
    hostsError.value = ''
    hostLines.value = new Map()
  },
)
const sourceText = computed(() =>
  syntax.value
    ? t('price_providers.editor.syntax', {
        line: String(syntax.value.line),
        message: syntax.value.message,
      })
    : sourceError.value,
)
const highlightLine = computed(() => syntax.value?.line ?? null)

function message(e: KuduCashError): string {
  const key = `error.${e.code}`
  return i18n.te(key) ? t(key, { ...e.params }) : t('error.unknown')
}
function showSaveError(raw: unknown): void {
  const e = KuduCashError.from(raw)
  switch (e.code) {
    case 'price_provider.syntax':
      syntax.value = { line: wholeNumber(e.params.line) ?? 1, message: e.params.message ?? '' }
      break
    case 'price_provider.invalid_name':
    case 'price_provider.duplicate_name':
      nameError.value = message(e)
      break
    case 'price_provider.invalid_host':
    case 'price_provider.host_is_address':
      hostLines.value = hostErrors(e, draft.hosts)
      break
    case 'price_provider.no_hosts':
    case 'price_provider.too_many_hosts':
      hostsError.value = message(e)
      break
    case 'price_provider.invalid_source':
      sourceError.value = message(e)
      break
    default:
      report(e)
  }
}

// --- Save, discard, approve ---
const saving = ref(false)
async function save(): Promise<void> {
  if (saving.value || connection.readOnly || !ready.value) return
  saving.value = true
  clearErrors()
  try {
    if (isNew) {
      const saved = await mutations.create(toDto(draft))
      keeping = false
      drafts.discard(draftRoute)
      toast.show({ text: t('price_providers.editor.saved', { name: saved.name }) })
      await router.replace(`${EDITOR_PATH}/${encodeURIComponent(saved.id)}`)
    } else {
      const saved = await mutations.update(providerId.value, toDto(draft))
      Object.assign(draft, draftOf(saved))
      drafts.discard(draftRoute)
      toast.show({ text: t('price_providers.editor.saved', { name: saved.name }) })
    }
  } catch (e) {
    showSaveError(e)
  } finally {
    saving.value = false
  }
}
function discard(): void {
  Object.assign(draft, baseline.value)
  clearErrors()
  drafts.discard(draftRoute)
}
const needsApproval = computed(() => !isNew && provider.data.value?.approved === false)
async function approve(): Promise<void> {
  if (providerId.value === null || !canApprove({ dirty: dirty.value })) return
  try {
    const saved = await mutations.approve(providerId.value)
    toast.show({ text: t('price_providers.editor.approved', { name: saved.name }) })
  } catch (e) {
    report(e)
  }
}

// --- Test run (the panel arrives with FEAT-PRICE-PROVIDERS 3.4's task; Mod+Enter asks for it) ---
const runnable = computed(() =>
  canRunTest({ isNew, approved: provider.data.value?.approved === true }),
)
const runRequests = ref(0)
function runTest(): void {
  if (runnable.value) runRequests.value++
}

function onKeydown(e: KeyboardEvent): void {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return
  if (e.key.toLowerCase() === 's') {
    e.preventDefault()
    void save()
  } else if (e.key === 'Enter') {
    e.preventDefault()
    runTest()
  }
}

// --- Delete ---
const deleting = ref(false)
const menuItems = computed<MenuItem[]>(() => [
  {
    id: 'price_providers.editor.delete',
    label: t('price_providers.editor.delete'),
    danger: true,
    disabled: connection.readOnly,
    run: () => {
      deleting.value = true
    },
  },
])
function deleted(): void {
  keeping = false
  drafts.discard(draftRoute)
  void router.push(EDITOR_PATH)
}

const title = computed(() =>
  isNew ? t('price_providers.editor.title_new') : (provider.data.value?.name ?? ''),
)
</script>

<template>
  <section class="editor" @keydown="onKeydown">
    <ViewHeader :title="title" :parent-path="t('price_providers.title')">
      <template v-if="ready" #primary>
        <KButton
          variant="primary"
          :pending="saving"
          :disabled="connection.readOnly"
          @click="save"
          >{{ t('price_providers.editor.save') }}</KButton
        >
      </template>
      <template v-if="!isNew && ready" #menu>
        <KMenu :items="menuItems" :label="t('price_providers.editor.more')">
          <template #trigger>
            <KIconButton :icon="Ellipsis" :label="t('price_providers.editor.more')" />
          </template>
        </KMenu>
      </template>
    </ViewHeader>

    <KEmptyState
      v-if="notFound"
      :title="t('price_providers.editor.not_found_title')"
      :text="t('price_providers.editor.not_found_text')"
    >
      <template #actions>
        <KLink :to="EDITOR_PATH">{{ t('price_providers.editor.back') }}</KLink>
      </template>
    </KEmptyState>
    <KInlineMessage v-else-if="provider.isError.value" tone="danger">
      {{ t('price_providers.load_error') }}
      <template #action>
        <KButton @click="provider.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="!ready" :rows="6" />
    <template v-else>
      <KInlineMessage v-if="needsApproval" tone="warning" class="editor__banner">
        {{ t('price_providers.editor.banner') }}
        <template #action>
          <div class="editor__approve">
            <KButton
              :disabled="!canApprove({ dirty }) || connection.readOnly"
              :aria-describedby="dirty ? 'editor-approve-hint' : undefined"
              @click="approve"
              >{{ t('price_providers.editor.approve') }}</KButton
            >
            <span v-if="dirty" id="editor-approve-hint" class="editor__hint">{{
              t('price_providers.editor.approve_blocked')
            }}</span>
          </div>
        </template>
      </KInlineMessage>

      <div class="editor__fields">
        <KField :label="t('price_providers.editor.name')" :error="nameError">
          <KTextInput v-model="draft.name" />
        </KField>
        <KField
          :label="t('price_providers.editor.hosts')"
          :hint="t('price_providers.editor.hosts_hint')"
          :error="hostsText"
        >
          <KTextarea v-model="draft.hosts" :rows="3" :label="t('price_providers.editor.hosts')" />
        </KField>
        <KField :label="t('price_providers.editor.source')" :error="sourceText">
          <KTextarea
            v-model="draft.source"
            variant="code"
            :rows="16"
            :highlight-line="highlightLine"
            :label="t('price_providers.editor.source')"
          />
        </KField>
        <div v-if="dirty" class="editor__discard">
          <KButton variant="ghost" @click="discard">{{
            t('price_providers.editor.discard')
          }}</KButton>
        </div>
      </div>

      <section
        class="editor__test"
        aria-labelledby="editor-test-title"
        :data-run-requests="runRequests"
      >
        <h2 id="editor-test-title" class="editor__test-title">
          {{ t('price_providers.editor.test_title') }}
        </h2>
        <div class="editor__run">
          <KButton
            :disabled="!runnable"
            :aria-describedby="runnable ? undefined : 'editor-run-hint'"
            @click="runTest"
            >{{ t('price_providers.editor.run_test') }}</KButton
          >
          <span v-if="!runnable" id="editor-run-hint" class="editor__hint">{{
            t('price_providers.editor.run_blocked')
          }}</span>
        </div>
      </section>
    </template>

    <DeleteProviderDialog
      v-if="deleting && provider.data.value"
      :provider="provider.data.value"
      @deleted="deleted"
      @close="deleting = false"
    />
  </section>
</template>

<style scoped>
.editor {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
  max-inline-size: calc(var(--k-space-9) * 12);
}
.editor__fields {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.editor__approve,
.editor__run {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--k-space-3);
}
.editor__hint {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.editor__test {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.editor__test-title {
  margin: 0;
  font-size: var(--k-text-lg);
}
</style>
