<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, onBeforeUnmount, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { KuduCashError } from '@/api/errors'
import type { BookFileDto } from '@/api/generated/types'
import { useCommandRegistry } from '@/commands/registry'
import KButton from '@/design-system/components/KButton.vue'
import KContextMenu from '@/design-system/components/KContextMenu.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import type { MenuItem } from '@/design-system/components/menu'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useRecentBooks } from '@/stores/recent'
import { useShellStore } from '@/stores/shell'
import { isKuduCashFile, sourceForPath } from '@/features/import-gnucash/commands'
import { useFailureReport } from '@/shell/session'
import { openBookAt } from './open'
import { isBookProblem, problemMessage } from './problems'

/**
 * The start screen (UX-APP-SHELL 2): recent books on desktop, the books folder in web
 * mode, and the actions. Problems from opening show inline (UX-APP-SHELL-AC2).
 */
const { t } = useI18n()
const router = useRouter()
const route = useRoute()
const client = useClient()
const platform = usePlatform()
const shell = useShellStore()
const recent = useRecentBooks()
const registry = useCommandRegistry()
const desktop = platform.mode === 'desktop'

/** One entry of the list, whichever mode fills it. */
interface Entry {
  key: string
  name: string
  /** Muted line beneath: the folder (desktop) or why it can't be opened. */
  detail: string | null
  available: boolean
  open: () => void
  path: string | null
}

/** The deep link a brand-new web tab started with, kept until a book is opened. */
const next = computed(() => route.query.next)

// Web: the server's books folder (UX-APP-SHELL 2.3).
const books = useQuery<BookFileDto[], KuduCashError>({
  queryKey: ['list_books'],
  enabled: !desktop,
  queryFn: async () => (await client.call('list_books', {}, { background: true })).books,
  // web.book_list_hidden: the server doesn't list books; the actions still apply.
  retry: false,
})
// Desktop: whether each recent book's file is still there (UX-APP-SHELL 2.2).
const recentPaths = computed(() => recent.books.map((b) => b.path))
const exists = useQuery<boolean[], KuduCashError>({
  queryKey: computed(() => ['book_files_exist', recentPaths.value]),
  enabled: computed(() => desktop && recentPaths.value.length > 0),
  queryFn: async () =>
    (await client.call('book_files_exist', { paths: recentPaths.value }, { background: true }))
      .exists,
})

const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, '')
const explanation = (b: BookFileDto): string | null =>
  b.status === 'unencrypted'
    ? t('shell.start.unencrypted')
    : b.status === 'not_a_kuducash_book'
      ? t('shell.start.not_a_kuducash_book')
      : null

const entries = computed<Entry[]>(() => {
  if (desktop) {
    return recent.books.map((b, i) => {
      const available = exists.data.value?.[i] ?? true
      return {
        key: b.path,
        name: b.name,
        detail: available ? folderOf(b.path) : t('shell.start.missing'),
        available,
        open: () => void openPath(b.path),
        path: b.path,
      }
    })
  }
  return [...(books.data.value ?? [])]
    .sort((a, b) => a.file_name.localeCompare(b.file_name))
    .map((b) => ({
      key: b.file_name,
      name: b.file_name,
      detail: explanation(b),
      available: b.status === 'unlockable',
      open: () =>
        void router.push({
          path: '/unlock',
          // A kept deep link goes on to the unlock screen (UX-APP-SHELL 4.3).
          query: {
            file: b.file_name,
            ...(typeof next.value === 'string' ? { next: next.value } : {}),
          },
        }),
      path: null,
    }))
})
const loading = computed(() => (desktop ? false : books.isFetching.value))

/** What went wrong last, shown inline with a next step. */
const dropMessage = ref<string | null>(null)
const problem = computed(() => {
  if (dropMessage.value) return dropMessage.value
  const p = shell.openProblem?.problem
  return p && isBookProblem(p) ? problemMessage(p, (k, params) => t(k, params ?? {})) : null
})
function clearProblem(): void {
  dropMessage.value = null
  shell.openProblem = null
}

async function openPath(path: string): Promise<void> {
  clearProblem()
  try {
    const result = await openBookAt(path, { client, router, shell, recent })
    if (result) shell.openProblem = { path, problem: result }
  } catch {
    // Errors reach the user through the client's error handling.
  }
}

const baseId = useId()
const optionId = (i: number) => `${baseId}-book-${String(i)}`
const active = ref(0)
function choose(e: Entry | undefined): void {
  if (e?.available) e.open()
}
function onKeydown(e: KeyboardEvent): void {
  const n = entries.value.length
  if (n === 0) return
  const moves: Record<string, number> = {
    ArrowDown: active.value + 1,
    ArrowUp: active.value - 1,
    Home: 0,
    End: n - 1,
  }
  if (e.key in moves) {
    e.preventDefault()
    active.value = Math.min(n - 1, Math.max(0, moves[e.key] ?? 0))
  } else if (e.key === 'Enter') {
    e.preventDefault()
    choose(entries.value[active.value])
  }
}

/** "Remove from list" for the active entry; the file isn't touched (FEAT-BOOK-CREATE-AC12). */
const menuItems = computed<MenuItem[]>(() => {
  const e = entries.value[active.value]
  if (!desktop || !e?.path) return []
  const path = e.path
  return [
    {
      id: 'book.recent.remove',
      label: t('shell.start.remove'),
      run: () => {
        recent.remove(path)
        active.value = Math.max(0, Math.min(active.value, recent.books.length - 1))
      },
    },
  ]
})

function openDialog(): void {
  clearProblem()
  void registry.byId('book.open')?.run()
}
const go = (path: string) => () => void router.push(path)

// Dropping a book opens it; a GnuCash book starts the import at step 2
// (FEAT-IMPORT-GNUCASH 1.2); anything else points to Import (FEAT-BOOK-CREATE 4.4).
const report = useFailureReport()
async function dropped(path: string): Promise<void> {
  clearProblem()
  try {
    const source = await sourceForPath(client, path)
    if (source === null) dropMessage.value = t('book.problem.not_a_kuducash_book')
    else await router.push({ path: '/start/import', query: { source: source.source } })
  } catch (e) {
    report(e)
  }
}
const stopDrop = desktop
  ? platform.onFileDrop((paths) => {
      const path = paths[0]
      if (path === undefined) return
      if (isKuduCashFile(path)) void openPath(path)
      else void dropped(path)
    })
  : () => undefined
onBeforeUnmount(stopDrop)
</script>

<template>
  <section class="start">
    <p class="start__name" aria-hidden="true">KuduCash</p>
    <ViewHeader :title="t('shell.start.title')" />
    <div aria-live="polite">
      <KInlineMessage v-if="problem" tone="danger" dismissible @dismiss="clearProblem">{{
        problem
      }}</KInlineMessage>
    </div>
    <KContextMenu v-if="entries.length > 0" :items="menuItems">
      <ul
        class="start__books"
        role="listbox"
        tabindex="0"
        :aria-label="desktop ? t('shell.start.recent') : t('shell.start.books')"
        :aria-activedescendant="optionId(active)"
        @keydown="onKeydown"
      >
        <li
          v-for="(e, i) in entries"
          :id="optionId(i)"
          :key="e.key"
          role="option"
          class="start__book"
          :class="{ 'start__book--active': i === active }"
          :aria-selected="i === active"
          :aria-disabled="!e.available"
          @click="((active = i), choose(e))"
          @contextmenu="active = i"
        >
          <span class="start__file">{{ e.name }}</span>
          <span v-if="e.detail" class="start__why">{{ e.detail }}</span>
        </li>
      </ul>
    </KContextMenu>
    <KEmptyState
      v-if="entries.length === 0 && !loading"
      :title="t('shell.start.empty_title')"
      :text="t('shell.start.empty_text')"
    >
      <template #actions>
        <KButton variant="primary" @click="go('/start/create')()">{{
          t('shell.start.create')
        }}</KButton>
        <KButton v-if="desktop" @click="openDialog">{{ t('shell.start.open') }}</KButton>
        <KButton @click="go('/start/import')()">{{ t('shell.start.import') }}</KButton>
      </template>
    </KEmptyState>
    <div v-else-if="entries.length > 0" class="start__actions">
      <KButton variant="primary" @click="go('/start/create')()">{{
        t('shell.start.create')
      }}</KButton>
      <KButton v-if="desktop" @click="openDialog">{{ t('shell.start.open') }}</KButton>
      <KButton @click="go('/start/import')()">{{ t('shell.start.import') }}</KButton>
    </div>
  </section>
</template>

<style scoped>
.start {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.start__name {
  margin: 0;
  color: var(--k-color-accent);
  font-size: var(--k-text-lg);
  font-weight: var(--k-weight-semibold);
}
.start__books {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-1);
  margin: 0;
  padding: var(--k-space-1);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
  list-style: none;
}
.start__books:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
.start__book {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-1);
  padding: var(--k-space-3) var(--k-space-4);
  border-radius: var(--k-radius-sm);
  cursor: pointer;
}
.start__book--active {
  background: var(--k-color-surface-selected);
}
.start__book[aria-disabled='true'] {
  color: var(--k-color-text-muted);
  cursor: default;
}
.start__why {
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.start__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-3);
}
@media (forced-colors: active) {
  .start__book--active {
    outline: 1px solid Highlight;
  }
}
</style>
