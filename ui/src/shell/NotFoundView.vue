<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import KLink from '@/design-system/components/KLink.vue'
import { useShellStore } from '@/stores/shell'
import ViewHeader from './ViewHeader.vue'

/** An unknown or stale route (UX-APP-SHELL 4.5): never a blank page. */
const { t } = useI18n()
const shell = useShellStore()
</script>

<template>
  <section class="not-found">
    <ViewHeader :title="t('shell.not_found.title')" />
    <p>{{ t('shell.not_found.text') }}</p>
    <KLink v-if="shell.state.kind === 'open'" to="/overview">{{
      t('shell.not_found.to_overview')
    }}</KLink>
    <KLink v-else to="/start">{{ t('shell.not_found.to_start') }}</KLink>
  </section>
</template>

<style scoped>
.not-found p {
  margin-block: 0 var(--k-space-4);
}
</style>
