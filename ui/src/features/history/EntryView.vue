<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import type { ChangeViewDto, SignModeDto } from '@/api/generated/types'
import { useClient } from '@/api'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OLink from '@/design-system/components/OLink.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import { useFormat } from '@/i18n/context'
import { numberFormat } from '@/i18n/format/cache'
import { formatTimestamp } from '@/i18n/format/date'
import type { MessageKey } from '@/i18n/msg'
import { parseCount } from '@/i18n/parse/count'
import NotFoundView from '@/shell/NotFoundView.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { renderReport } from '@/features/import-gnucash/report'
import { usePlatform } from '@/platform/platform'
import { useFailureReport } from '@/shell/session'
import { usePrefsStore } from '@/stores/prefs'
import ChangeBlock from './ChangeBlock.vue'
import type { DiffContext } from './diff'
import { originLabel, summaryText } from './present'
import { useEntryChanges, useHistoryEntry } from './queries'

/** One history entry and its changes (FEAT-HISTORY 4). */
const { t } = useI18n()
const tr = (key: string, params?: Record<string, string>) => t(key, params ?? {})
const route = useRoute()
const ctx = useFormat()
const prefs = usePrefsStore()
const expert = computed(() => prefs.prefs.expert)
const seq = computed(() => parseCount(String(route.params.seq), 0))
const sign = computed<SignModeDto>(() => (expert.value ? 'expert' : 'plain'))

const client = useClient()
const platform = usePlatform()
const failure = useFailureReport()

const entry = useHistoryEntry(seq)
const changes = useEntryChanges(seq, sign)
const accounts = useAllAccounts()
const commodities = useAllCommodities()

const notFound = computed(() => entry.error.value?.code === 'app.not_found')
const row = computed(() => entry.data.value?.row ?? null)
const title = computed(() =>
  row.value ? summaryText(row.value.summary, tr, ctx.value) : t('history.entry.title'),
)
const when = computed(() => (row.value ? formatTimestamp(row.value.recorded_at, ctx.value) : ''))
const KINDS = {
  command: 'history.kind.command.expert',
  undo: 'history.kind.undo.expert',
  redo: 'history.kind.redo.expert',
  audit: 'history.kind.audit.expert',
} as const satisfies Record<string, MessageKey>
const expertLine = computed(() =>
  row.value && expert.value
    ? `${t(KINDS[row.value.kind])} · ${originLabel(row.value, true, tr) ?? ''}`
    : null,
)
const original = computed(() => {
  const r = row.value
  if (!r || (r.kind !== 'undo' && r.kind !== 'redo') || r.target === null) return null
  return entry.data.value?.target_exists ? `/history/entries/${String(r.target)}` : null
})

/** More than 20 changes: blocks start collapsed and the header counts them (4.4). */
const many = computed(() => (row.value?.change_count ?? 0) > 20)
const countLines = computed(() => {
  if (!many.value) return []
  const n = numberFormat(ctx.value.formats, { maximumFractionDigits: 0 })
  return (entry.data.value?.counts ?? []).flatMap((c) =>
    (['added', 'changed', 'removed'] as const)
      .filter((op) => c[op] > 0)
      .map((op) => t(`history.count.${c.entity}.${op}`, { count: n.format(c[op]) }, c[op])),
  )
})

const diffContext = computed<DiffContext>(() => ({
  accounts: new Map((accounts.data.value ?? []).map((a) => [a.id, a])),
  commodities: new Map((commodities.data.value ?? []).map((c) => [c.id, c])),
  deleted: changes.deleted.value,
  expert: expert.value,
}))

/** Derived changes go under the change that caused them (4.3). */
const blocks = computed(() => {
  const all = changes.changes.value
  const parents = new Set(
    all.filter((c) => c.entity.kind === 'transaction').map((c) => (c.entity as { id: string }).id),
  )
  const derivedOf = new Map<string, ChangeViewDto[]>()
  const top: ChangeViewDto[] = []
  for (const c of all) {
    if (c.derived_from !== null && parents.has(c.derived_from)) {
      derivedOf.set(c.derived_from, [...(derivedOf.get(c.derived_from) ?? []), c])
    } else top.push(c)
  }
  return top.map((c) => ({
    change: c,
    derived: c.entity.kind === 'transaction' ? (derivedOf.get(c.entity.id) ?? []) : [],
  }))
})

/** An import's report, kept with its audit entry (FEAT-IMPORT-GNUCASH 12.5, 13). */
async function saveReport(): Promise<void> {
  try {
    const report = await client.call('history_entry_details', { seq: seq.value })
    if (report === null) return
    const c = { t: tr, format: ctx.value, expert: expert.value }
    await platform.saveTextFile(
      t('import.report.file_report', { name: report.suggested_name }),
      renderReport(report, c),
    )
  } catch (e) {
    failure(e)
  }
}

// More blocks load as the end of the list scrolls into view; the button does it by keyboard.
const sentinel = ref<HTMLElement | null>(null)
let observer: IntersectionObserver | null = null
watch(sentinel, (el) => {
  observer?.disconnect()
  if (!el) return
  observer = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) changes.loadMore()
  })
  observer.observe(el)
})
onBeforeUnmount(() => {
  observer?.disconnect()
})
</script>

<template>
  <NotFoundView v-if="notFound" />
  <section v-else class="entry-view">
    <ViewHeader :title="title" />
    <OSkeleton v-if="entry.isPending.value" :rows="4" />
    <OInlineMessage v-else-if="entry.isError.value || changes.isError.value" tone="danger">
      {{ t('history.entry.error') }}
      <template #action>
        <OButton
          @click="
            () => {
              void entry.refetch()
              void changes.retry()
            }
          "
          >{{ t('shell.fatal.retry') }}</OButton
        >
      </template>
    </OInlineMessage>
    <template v-if="row">
      <div class="entry-view__meta">
        <p>{{ when }}</p>
        <p v-if="expertLine">{{ expertLine }}</p>
        <p v-if="original">
          <OLink :to="original">{{ t('history.entry.original') }}</OLink>
        </p>
        <ul v-if="countLines.length > 0" class="entry-view__counts">
          <li v-for="line in countLines" :key="line">{{ line }}</li>
        </ul>
      </div>
      <p v-if="row.kind === 'audit'" class="entry-view__audit">{{ t('history.entry.audit') }}</p>
      <div v-if="row.has_details" class="entry-view__details">
        <OButton @click="saveReport">{{ t('history.entry.save_import_report') }}</OButton>
        <p class="entry-view__note">{{ t('import.result.plaintext_note') }}</p>
      </div>
      <OSkeleton v-else-if="changes.isPending.value" :rows="4" />
      <div v-else class="entry-view__blocks">
        <ChangeBlock
          v-for="b in blocks"
          :key="`${b.change.entity.kind}:${'id' in b.change.entity ? b.change.entity.id : ''}`"
          :change="b.change"
          :derived="b.derived"
          :diff-context="diffContext"
          :collapsed="many"
        />
        <div v-if="changes.hasMore.value" ref="sentinel" class="entry-view__more">
          <OButton @click="changes.loadMore()">{{ t('history.entry.more') }}</OButton>
        </div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.entry-view__meta {
  color: var(--o-color-text-muted);
  margin-block-end: var(--o-space-4);
}
.entry-view__meta p {
  margin: 0 0 var(--o-space-1);
}
.entry-view__counts {
  margin: var(--o-space-2) 0 0;
  padding-inline-start: var(--o-space-5);
  color: var(--o-color-text);
}
.entry-view__audit {
  margin: 0;
}
.entry-view__details {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--o-space-2);
  margin-block-start: var(--o-space-4);
}
.entry-view__note {
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.entry-view__more {
  padding-block: var(--o-space-4);
}
</style>
