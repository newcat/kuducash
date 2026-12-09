<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ViewHeader from '@/shell/ViewHeader.vue'

const { t } = useI18n()
</script>

<template>
  <ViewHeader :title="t('history.entry.title')" />
</template>
