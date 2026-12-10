<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CsvRoleDto } from '@/api/generated/types'
import OSelect from '@/design-system/components/OSelect.vue'
import { ROLES } from './layout'

/**
 * The first rows of the file with a role picker above each column (FEAT-IMPORT-CSV 3.1). It
 * scrolls sideways, the pickers stay in view.
 */
const props = defineProps<{
  /** The column names from the header, empty where there is none. */
  columns: readonly string[]
  rows: readonly (readonly string[])[]
  roles: readonly CsvRoleDto[]
}>()
const emit = defineEmits<{ role: [column: number, role: CsvRoleDto] }>()
const { t } = useI18n()

const options = computed(() =>
  ROLES.map((value) => ({ value, label: t(`import_bank.csv.roles.${value}`) })),
)

const nameOf = (i: number): string => {
  const name = props.columns[i]
  return name !== undefined && name !== ''
    ? name
    : t('import_bank.csv.column_n', { n: String(i + 1) })
}
</script>

<template>
  <div class="csv-preview" tabindex="-1">
    <table class="csv-preview__table" :aria-label="t('import_bank.csv.preview')">
      <thead>
        <tr class="csv-preview__roles">
          <th v-for="(_, i) in roles" :key="i" scope="col">
            <OSelect
              :model-value="roles[i] ?? 'ignore'"
              :options="options"
              :label="t('import_bank.csv.role_of', { column: nameOf(i) })"
              @update:model-value="(r) => emit('role', i, r)"
            />
          </th>
        </tr>
        <tr class="csv-preview__names">
          <th v-for="(_, i) in roles" :key="i" scope="col">{{ nameOf(i) }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, r) in rows" :key="r">
          <td v-for="(_, i) in roles" :key="i">{{ row[i] ?? '' }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.csv-preview {
  overflow: auto;
  max-block-size: calc(var(--o-space-9) * 6);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
}
.csv-preview__table {
  border-collapse: separate;
  border-spacing: 0;
  min-inline-size: 100%;
  font-size: var(--o-text-body);
}
.csv-preview__roles th,
.csv-preview__names th {
  position: sticky;
  background: var(--o-color-surface-raised);
  text-align: start;
  font-weight: var(--o-weight-semibold);
  white-space: nowrap;
  padding: var(--o-space-2) var(--o-space-3);
}
.csv-preview__roles th {
  inset-block-start: 0;
  z-index: 2;
}
.csv-preview__names th {
  inset-block-start: calc(var(--o-control-height) + var(--o-space-4));
  z-index: 1;
  border-block-end: 1px solid var(--o-color-border);
}
.csv-preview__table td {
  padding: var(--o-space-2) var(--o-space-3);
  white-space: nowrap;
  max-inline-size: calc(var(--o-space-9) * 6);
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
