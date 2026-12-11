<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BucketDto, BucketKindDto, MissingPriceDto } from '@/api/generated/types'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OLink from '@/design-system/components/OLink.vue'
import { useFormat } from '@/i18n/context'
import { missingMessage } from '../present'

/**
 * The warning above a chart whose values are incomplete (FEAT-REPORTS-BASIC 3.5): the commodities
 * and periods without prices, and a link to add one for the first of them.
 */
const props = defineProps<{
  missing: readonly MissingPriceDto[]
  buckets: readonly BucketDto[]
  kind: BucketKindDto
}>()
const { t } = useI18n()
const ctx = useFormat()
const list = computed(() => missingMessage(props.missing, props.buckets, props.kind, ctx.value))
const firstMissing = computed(() => props.missing[0]?.commodity)
</script>

<template>
  <OInlineMessage v-if="missing.length > 0" tone="warning">
    {{ t('reports.incomplete.message', { list }) }}
    <template #action>
      <OLink :to="{ path: '/prices', query: { focus: firstMissing } }">
        {{ t('reports.incomplete.add_price') }}
      </OLink>
    </template>
  </OInlineMessage>
</template>
