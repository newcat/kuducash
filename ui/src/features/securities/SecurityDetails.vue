<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { CommodityDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import { detailValues } from './present'

/** The Details card of a security's page (FEAT-COMMODITIES 3.3). */
const props = defineProps<{ security: CommodityDto; readOnly: boolean }>()
const emit = defineEmits<{ edit: [] }>()
const { t } = useI18n()

const entries = computed(() => {
  const v = detailValues(props.security)
  return [
    { label: t('securities.form.name'), value: v.name },
    { label: t('securities.form.symbol'), value: v.symbol },
    { label: t('securities.form.isin'), value: v.isin },
    { label: t('securities.form.exchange'), value: v.exchange },
    { label: t('securities.form.places'), value: v.places },
  ]
})
</script>

<template>
  <section class="details" aria-labelledby="security-details-title">
    <div class="details__head">
      <h2 id="security-details-title" class="details__title">
        {{ t('securities.details.title') }}
      </h2>
      <KButton :disabled="readOnly" @click="emit('edit')">{{
        t('securities.details.edit')
      }}</KButton>
    </div>
    <dl class="details__values">
      <template v-for="e in entries" :key="e.label">
        <dt>{{ e.label }}</dt>
        <dd>{{ e.value ?? '—' }}</dd>
      </template>
    </dl>
  </section>
</template>

<style scoped>
/* A bordered card, like Online price: Edit stays next to what it edits. */
.details {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  max-inline-size: calc(var(--k-space-9) * 9);
  margin-block-end: var(--k-space-5);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
}
.details__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-3);
}
.details__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
.details__values {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--k-space-1) var(--k-space-5);
  margin: 0;
}
.details__values dt {
  color: var(--k-color-text-muted);
}
.details__values dd {
  margin: 0;
  overflow-wrap: anywhere;
}
</style>
