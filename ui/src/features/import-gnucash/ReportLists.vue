<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ImportReportDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import ImportItemsList, { type ItemGroup } from './ImportItemsList.vue'
import {
  COUNTED_ADJUSTMENTS,
  adjustmentKindLabel,
  adjustmentLine,
  formatCount,
  groupByKind,
  notImportedLine,
  type PresentContext,
} from './present'

/** The two collapsible lists of a ready check and of the result (FEAT-IMPORT-GNUCASH 2.3,
 * 2.7): what will be (or was) adjusted, and what isn't imported. */
const props = defineProps<{ report: ImportReportDto; ctx: PresentContext }>()
const { t } = useI18n()

const showAdjusted = ref(false)
const showNotImported = ref(false)
const n = (v: number) => formatCount(v, props.ctx.format)
const groups = computed<ItemGroup[]>(() =>
  groupByKind(props.report.adjustments).map((g) => ({
    kind: g.kind,
    label: adjustmentKindLabel(g.kind, props.ctx),
    count: n(g.items.length),
    lines: COUNTED_ADJUSTMENTS.has(g.kind) ? [] : g.items.map((a) => adjustmentLine(a, props.ctx)),
  })),
)
</script>

<template>
  <section class="lists__list">
    <h3 class="lists__heading">
      <KButton variant="ghost" :aria-expanded="showAdjusted" @click="showAdjusted = !showAdjusted">
        {{ t('import.check.adjusted') }} ({{ n(report.adjustments.length) }})
      </KButton>
    </h3>
    <template v-if="showAdjusted">
      <p v-if="report.adjustments.length === 0" class="lists__plain-text">
        {{ t('import.check.nothing_adjusted') }}
      </p>
      <ImportItemsList v-else :label="t('import.check.adjusted')" :groups="groups" />
    </template>
  </section>
  <section class="lists__list">
    <h3 class="lists__heading">
      <KButton
        variant="ghost"
        :aria-expanded="showNotImported"
        @click="showNotImported = !showNotImported"
      >
        {{ t('import.check.not_imported') }}
      </KButton>
    </h3>
    <template v-if="showNotImported">
      <p v-if="report.not_imported.length === 0" class="lists__plain-text">
        {{ t('import.check.nothing_left_out') }}
      </p>
      <ul v-else class="lists__plain">
        <li v-for="k in report.not_imported" :key="k.kind">{{ notImportedLine(k, ctx) }}</li>
      </ul>
    </template>
  </section>
</template>

<style scoped>
.lists__heading {
  margin: 0;
  font-size: var(--k-text-md);
}
.lists__list {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
}
.lists__plain {
  margin: 0;
  padding-inline-start: var(--k-space-5);
}
.lists__plain-text {
  margin: 0;
}
</style>
