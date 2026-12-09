<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { useFormat } from '@/i18n/context'
import { fieldText, type FieldDiff, type FieldRow } from './diff'
import FieldValueView from './FieldValueView.vue'

/**
 * Rows of field, before and after (FEAT-HISTORY 5.3). The before value is struck through,
 * and screen readers hear "was …, now …": colour is never the only marker (P10).
 */
const { diff } = defineProps<{ diff: FieldDiff }>()
const { t } = useI18n()
const ctx = useFormat()
const tr = (k: string, p?: Record<string, string>) => t(k, p ?? {})

function speech(row: FieldRow): string {
  const text = (v: FieldRow['before']) => (v ? fieldText(v, tr, ctx.value) : '')
  return t('history.diff.was_now', { before: text(row.before), after: text(row.after) })
}
</script>

<template>
  <div class="field-changes">
    <dl v-if="diff.fields.length > 0" class="field-changes__fields">
      <div v-for="row in diff.fields" :key="row.label" class="field-changes__row">
        <dt>{{ t(row.label) }}</dt>
        <dd v-if="row.before && row.after">
          <span aria-hidden="true">
            <del><FieldValueView :value="row.before" /></del>
            <span class="field-changes__arrow"> → </span>
            <FieldValueView :value="row.after" />
          </span>
          <span class="o-visually-hidden">{{ speech(row) }}</span>
        </dd>
        <dd v-else-if="row.after"><FieldValueView :value="row.after" /></dd>
        <dd v-else-if="row.before"><FieldValueView :value="row.before" /></dd>
      </div>
    </dl>
    <ul v-if="diff.lines.length > 0" class="field-changes__lines">
      <li v-for="(line, i) in diff.lines" :key="i" class="field-changes__line">
        <p class="field-changes__line-head">
          <template v-if="diff.kind === 'changed' && line.status === 'added'"
            >{{ t('history.diff.line_added') }}:
          </template>
          <template v-else-if="diff.kind === 'changed' && line.status === 'removed'"
            >{{ t('history.diff.line_removed') }}:
          </template>
          <FieldValueView :value="line.account" />
        </p>
        <FieldChanges :diff="{ kind: diff.kind, fields: line.fields, lines: [] }" />
      </li>
    </ul>
  </div>
</template>

<style scoped>
.field-changes__fields {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--o-space-1) var(--o-space-4);
  margin: 0;
}
.field-changes__row {
  display: contents;
}
.field-changes__row dt {
  color: var(--o-color-text-muted);
}
.field-changes__row dd {
  margin: 0;
}
.field-changes__row del {
  color: var(--o-color-text-muted);
}
.field-changes__lines {
  list-style: none;
  margin: var(--o-space-2) 0 0;
  padding: 0;
  display: grid;
  gap: var(--o-space-2);
}
.field-changes__line-head {
  margin: 0 0 var(--o-space-1);
  font-weight: var(--o-font-weight-medium);
}
</style>
