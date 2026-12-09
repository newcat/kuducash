<script setup lang="ts">
import { computed, ref, shallowRef, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { ImportCheckDto, ProblemDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { usePlatform } from '@/platform/platform'
import { useFailureReport } from '@/shell/session'
import { usePrefsStore } from '@/stores/prefs'
import ImportItemsList, { type ItemGroup } from './ImportItemsList.vue'
import {
  COUNTED_ADJUSTMENTS,
  adjustmentKindLabel,
  adjustmentLine,
  formatCount,
  groupByKind,
  notImportedLine,
  problemKindLabel,
  problemLine,
  type PresentContext,
} from './present'
import { allItems } from './queries'
import { renderProblemList } from './report'

/**
 * Step 2 (FEAT-IMPORT-GNUCASH 2.3): a ready book with its counts, what will be adjusted
 * and what isn't imported; or a blocked one with every problem, grouped by kind.
 */
const props = defineProps<{ source: string; check: ImportCheckDto }>()
const emit = defineEmits<{ continue: []; chooseAnother: []; cancel: [] }>()
const { t } = useI18n()
const client = useClient()
const platform = usePlatform()
const format = useFormat()
const prefs = usePrefsStore()
const report = useFailureReport()
const noteId = useId()

const ctx = computed<PresentContext>(() => ({
  t: (k, p) => t(k, p ?? {}),
  format: format.value,
  expert: prefs.prefs.expert,
}))
const r = computed(() => props.check.report)
const n = (v: number) => formatCount(v, format.value)
const counts = computed(() => [
  { label: t('import.check.accounts'), value: n(r.value.counts.accounts) },
  { label: t('import.check.categories'), value: n(r.value.counts.categories) },
  { label: t('import.check.transactions'), value: n(r.value.counts.transactions) },
  { label: t('import.check.prices'), value: n(r.value.counts.prices) },
  { label: t('import.check.securities'), value: n(r.value.counts.securities) },
])
const range = computed(() => {
  const { first_date: first, last_date: last } = r.value.counts
  if (first === null || last === null) return t('import.check.no_transactions')
  return t('import.check.date_range', {
    from: formatDate(first, format.value, 'medium'),
    to: formatDate(last, format.value, 'medium'),
  })
})

const showAdjusted = ref(false)
const showNotImported = ref(false)
const adjustmentGroups = computed<ItemGroup[]>(() =>
  groupByKind(r.value.adjustments).map((g) => ({
    kind: g.kind,
    label: adjustmentKindLabel(g.kind, ctx.value),
    count: n(g.items.length),
    lines: COUNTED_ADJUSTMENTS.has(g.kind) ? [] : g.items.map((a) => adjustmentLine(a, ctx.value)),
  })),
)

// Blocked: the counts per kind come with the check; the problems are fetched page by page.
const problems = shallowRef<ProblemDto[]>([])
watch(
  () => [props.source, props.check] as const,
  async ([source, check]) => {
    problems.value = []
    if (check.ready) return
    try {
      const items = await allItems(client, source, 'problems')
      problems.value = items.flatMap((i) => (i.type === 'problem' ? [i.problem] : []))
    } catch (e) {
      report(e)
    }
  },
  { immediate: true },
)
const problemGroups = computed<ItemGroup[]>(() => {
  const byKind = new Map(groupByKind(problems.value).map((g) => [g.kind, g.items]))
  return props.check.counts_by_kind.map((k) => ({
    kind: k.kind,
    label: problemKindLabel(k.kind, ctx.value),
    count: n(k.count),
    lines: (byKind.get(k.kind) ?? []).map((p) => problemLine(p, ctx.value)),
  }))
})

// Save list…: the plaintext notice stands next to the button (section 13.3).
async function saveList(): Promise<void> {
  try {
    const items = await allItems(client, props.source, 'problems')
    const list = items.flatMap((i) => (i.type === 'problem' ? [i.problem] : []))
    const name = r.value.suggested_name
    await platform.saveTextFile(
      t('import.report.file_problems', { name }),
      renderProblemList(r.value.file_name, list, ctx.value),
    )
  } catch (e) {
    report(e)
  }
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Enter' || !props.check.ready) return
  const target = e.target as HTMLElement | null
  // Buttons and the list handle their own Enter.
  if (target && (target.tagName === 'BUTTON' || target.getAttribute('role') === 'region')) return
  e.preventDefault()
  emit('continue')
}
</script>

<template>
  <div class="check" @keydown="onKeydown">
    <template v-if="check.ready">
      <dl class="check__facts">
        <div>
          <dt>{{ t('import.check.file') }}</dt>
          <dd>{{ r.file_name }}</dd>
        </div>
        <div>
          <dt>{{ t('import.check.transactions_range') }}</dt>
          <dd>{{ range }}</dd>
        </div>
        <div v-for="c in counts" :key="c.label">
          <dt>{{ c.label }}</dt>
          <dd class="check__number">{{ c.value }}</dd>
        </div>
      </dl>
      <OInlineMessage v-if="r.may_be_open" tone="warning">{{
        t('import.check.may_be_open')
      }}</OInlineMessage>
      <section class="check__list">
        <h3 class="check__heading">
          <OButton
            variant="ghost"
            :aria-expanded="showAdjusted"
            @click="showAdjusted = !showAdjusted"
          >
            {{ t('import.check.adjusted') }} ({{ n(r.adjustments.length) }})
          </OButton>
        </h3>
        <template v-if="showAdjusted">
          <p v-if="r.adjustments.length === 0">{{ t('import.check.nothing_adjusted') }}</p>
          <ImportItemsList v-else :label="t('import.check.adjusted')" :groups="adjustmentGroups" />
        </template>
      </section>
      <section class="check__list">
        <h3 class="check__heading">
          <OButton
            variant="ghost"
            :aria-expanded="showNotImported"
            @click="showNotImported = !showNotImported"
          >
            {{ t('import.check.not_imported') }}
          </OButton>
        </h3>
        <template v-if="showNotImported">
          <p v-if="r.not_imported.length === 0">{{ t('import.check.nothing_left_out') }}</p>
          <ul v-else class="check__plain">
            <li v-for="k in r.not_imported" :key="k.kind">{{ notImportedLine(k, ctx) }}</li>
          </ul>
        </template>
      </section>
      <div class="check__actions">
        <OButton variant="primary" @click="emit('continue')">{{ t('setup.continue') }}</OButton>
        <OButton @click="emit('chooseAnother')">{{ t('import.check.choose_another') }}</OButton>
        <OButton variant="ghost" @click="emit('cancel')">{{ t('setup.cancel') }}</OButton>
      </div>
    </template>
    <template v-else>
      <OInlineMessage tone="danger">{{ t('import.check.blocked') }}</OInlineMessage>
      <p class="check__hint">{{ t('import.check.fix_hint') }}</p>
      <ImportItemsList :label="t('import.check.problem_counts')" :groups="problemGroups" />
      <p :id="noteId" class="check__note">{{ t('import.check.plaintext_note') }}</p>
      <div class="check__actions">
        <OButton variant="primary" :aria-describedby="noteId" @click="saveList">{{
          t('import.check.save_list')
        }}</OButton>
        <OButton @click="emit('chooseAnother')">{{ t('import.check.choose_another') }}</OButton>
        <OButton variant="ghost" @click="emit('cancel')">{{ t('setup.cancel') }}</OButton>
      </div>
    </template>
  </div>
</template>

<style scoped>
.check {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
}
.check__facts {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--o-space-2) var(--o-space-5);
  margin: 0;
}
.check__facts > div {
  display: contents;
}
.check__facts dt {
  color: var(--o-color-text-muted);
}
.check__facts dd {
  margin: 0;
  overflow-wrap: anywhere;
}
.check__number {
  font-variant-numeric: tabular-nums;
}
.check__heading {
  margin: 0;
  font-size: var(--o-text-md);
}
.check__list {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.check__plain {
  margin: 0;
  padding-inline-start: var(--o-space-5);
}
.check__hint,
.check__note {
  margin: 0;
}
.check__note {
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.check__actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-3);
}
</style>
