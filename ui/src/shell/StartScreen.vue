<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type { BookFileDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import { usePlatform } from '@/platform/platform'
import ViewHeader from './ViewHeader.vue'

/** The start screen (UX-APP-SHELL 2). The flows behind its actions arrive in M6. */
const { t } = useI18n()
const router = useRouter()
const client = useClient()
const platform = usePlatform()
const desktop = platform.mode === 'desktop'

// Desktop lists recent books, an app preference that FEAT-BOOK-CREATE fills (M6).
const books = useQuery<BookFileDto[], OcashError>({
  queryKey: ['list_books'],
  enabled: !desktop,
  queryFn: async () => (await client.call('list_books', {}, { background: true })).books,
  // web.book_list_hidden: the server doesn't list books; the actions still apply.
  retry: false,
})
const entries = computed(() =>
  [...(books.data.value ?? [])].sort((a, b) => a.file_name.localeCompare(b.file_name)),
)
const explanation = (b: BookFileDto): string | null =>
  b.status === 'unencrypted'
    ? t('shell.start.unencrypted')
    : b.status === 'not_an_ocash_book'
      ? t('shell.start.not_an_ocash_book')
      : null

const baseId = useId()
const optionId = (i: number) => `${baseId}-book-${String(i)}`
const active = ref(0)
function choose(b: BookFileDto | undefined) {
  if (b?.status === 'unlockable')
    void router.push({ path: '/unlock', query: { file: b.file_name } })
}
function onKeydown(e: KeyboardEvent) {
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
const go = (path: string) => () => void router.push(path)
</script>

<template>
  <section class="start">
    <p class="start__name" aria-hidden="true">ocash</p>
    <ViewHeader :title="t('shell.start.title')" />
    <ul
      v-if="entries.length > 0"
      class="start__books"
      role="listbox"
      tabindex="0"
      :aria-label="t('shell.start.books')"
      :aria-activedescendant="optionId(active)"
      @keydown="onKeydown"
    >
      <li
        v-for="(b, i) in entries"
        :id="optionId(i)"
        :key="b.file_name"
        role="option"
        class="start__book"
        :class="{ 'start__book--active': i === active }"
        :aria-selected="i === active"
        :aria-disabled="b.status !== 'unlockable'"
        @click="((active = i), choose(b))"
      >
        <span class="start__file">{{ b.file_name }}</span>
        <span v-if="explanation(b)" class="start__why">{{ explanation(b) }}</span>
      </li>
    </ul>
    <OEmptyState
      v-if="entries.length === 0 && !books.isFetching.value"
      :title="t('shell.start.empty_title')"
      :text="t('shell.start.empty_text')"
    >
      <template #actions>
        <OButton variant="primary" @click="go('/start/create')()">{{
          t('shell.start.create')
        }}</OButton>
        <OButton v-if="desktop" @click="go('/start/open')()">{{ t('shell.start.open') }}</OButton>
        <OButton @click="go('/start/import')()">{{ t('shell.start.import') }}</OButton>
      </template>
    </OEmptyState>
    <div v-else-if="entries.length > 0" class="start__actions">
      <OButton variant="primary" @click="go('/start/create')()">{{
        t('shell.start.create')
      }}</OButton>
      <OButton v-if="desktop" @click="go('/start/open')()">{{ t('shell.start.open') }}</OButton>
      <OButton @click="go('/start/import')()">{{ t('shell.start.import') }}</OButton>
    </div>
  </section>
</template>

<style scoped>
.start {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.start__name {
  margin: 0;
  color: var(--o-color-accent);
  font-size: var(--o-text-lg);
  font-weight: var(--o-weight-semibold);
}
.start__books {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-1);
  margin: 0;
  padding: var(--o-space-1);
  border: 1px solid var(--o-color-border-subtle);
  border-radius: var(--o-radius-md);
  list-style: none;
}
.start__books:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.start__book {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-1);
  padding: var(--o-space-3) var(--o-space-4);
  border-radius: var(--o-radius-sm);
  cursor: pointer;
}
.start__book--active {
  background: var(--o-color-surface-selected);
}
.start__book[aria-disabled='true'] {
  color: var(--o-color-text-muted);
  cursor: default;
}
.start__why {
  font-size: var(--o-text-sm);
}
.start__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
@media (forced-colors: active) {
  .start__book--active {
    outline: 1px solid Highlight;
  }
}
</style>
