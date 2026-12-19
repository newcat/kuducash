<script setup lang="ts">
import type { UseQueryReturnType } from '@tanstack/vue-query'
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { RouteLocationRaw } from 'vue-router'
import type { KuduCashError } from '@/api/errors'
import type { OverviewFigureResultDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { useDelayedFlag } from '@/design-system/components/pending'

/**
 * The frame of a key figure (FEAT-OVERVIEW 2): a skeleton while it loads, a message with Try
 * again when it fails, otherwise one link (one tab stop) to the report behind it. `label` is the
 * link's accessible name: title, value, context and warning text. `marker` is the warning text of
 * an incomplete value; its icon is decoration, the text is in `label`.
 */
const props = defineProps<{
  title: string
  to: RouteLocationRaw
  query: UseQueryReturnType<OverviewFigureResultDto, KuduCashError>
  label: string | null
  marker?: string | null
}>()

const { t } = useI18n()
const loading = computed(() => props.query.data.value === undefined && !props.query.isError.value)
const showSkeleton = useDelayedFlag(loading)
const failed = computed(() => props.query.isError.value && props.query.data.value === undefined)
</script>

<template>
  <section class="figure-tile" :aria-busy="loading">
    <h2 class="figure-tile__title">{{ title }}</h2>
    <KInlineMessage v-if="failed" tone="info">
      {{ t('overview.figure_error') }}
      <template #action>
        <KButton @click="void query.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="loading" :rows="showSkeleton ? 3 : 0" />
    <!-- An empty book has no figure to open a report for; the view shows its empty state instead. -->
    <RouterLink
      v-else-if="query.data.value?.kind !== 'empty_book'"
      :to="to"
      class="figure-tile__link"
      :aria-label="label ?? undefined"
    >
      <p class="figure-tile__value">
        <slot name="value" />
        <KTooltip v-if="marker" :text="marker">
          <span class="figure-tile__marker" data-testid="figure-marker" aria-hidden="true">
            <KIcon :icon="TriangleAlert" />
          </span>
        </KTooltip>
      </p>
      <!-- A space between the lines, so the link's text has them as words of its name (AC14). -->
      {{ ' ' }}
      <p v-if="$slots.context" class="figure-tile__context"><slot name="context" /></p>
      <slot name="extra" />
    </RouterLink>
  </section>
</template>

<style scoped>
.figure-tile {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  padding: var(--k-space-5);
  background: var(--k-color-surface);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
  min-inline-size: 0;
}
.figure-tile__title {
  margin: 0;
  font-size: var(--k-text-sm);
  font-weight: var(--k-weight-medium);
  color: var(--k-color-text-muted);
}
.figure-tile__link {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  color: inherit;
  text-decoration: none;
  border-radius: var(--k-radius-sm);
}
.figure-tile__link:hover {
  background: var(--k-color-surface-hover);
}
.figure-tile__value {
  display: flex;
  align-items: baseline;
  gap: var(--k-space-3);
  margin: 0;
  font-size: var(--k-text-xl);
  font-weight: var(--k-weight-semibold);
  font-variant-numeric: var(--k-font-numeric);
}
.figure-tile__marker {
  display: inline-flex;
  color: var(--k-color-warning);
}
.figure-tile__context {
  margin: 0;
  color: var(--k-color-text-muted);
  font-variant-numeric: var(--k-font-numeric);
}
</style>
