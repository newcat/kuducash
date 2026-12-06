<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import OLink from '@/design-system/components/OLink.vue'
import ViewHeader from './ViewHeader.vue'

/** A placeholder until FEAT-BOOK-CREATE (M6, plan decision 12). */
const { t } = useI18n()
</script>

<template>
  <section>
    <ViewHeader :title="t('shell.migration.title')" />
    <p class="placeholder__text">{{ t('shell.placeholder') }}</p>
    <OLink to="/start">{{ t('shell.back_to_start') }}</OLink>
  </section>
</template>

<style scoped>
.placeholder__text {
  margin-block: 0 var(--o-space-4);
}
</style>
