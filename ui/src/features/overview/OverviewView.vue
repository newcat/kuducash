<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ViewHeader from '@/shell/ViewHeader.vue'

/** Overview: only its header in M5; FEAT-OVERVIEW brings the content (plan decision 13). */
const { t } = useI18n()
</script>

<template>
  <ViewHeader :title="t('shell.area.overview')" />
</template>
