<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ViewHeader from '@/shell/ViewHeader.vue'

/** Settings: Task 14 adds the Preferences section; the Book section is M6. */
const { t } = useI18n()
</script>

<template>
  <ViewHeader :title="t('shell.settings')" />
</template>
