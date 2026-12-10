<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { AccountDto } from '@/api/generated/types'
import ViewHeader from '@/shell/ViewHeader.vue'

/** The statement import view (FEAT-IMPORT-BANK 2): the flow itself arrives with the file step. */
defineProps<{ account: AccountDto }>()
const { t } = useI18n()
</script>

<template>
  <div class="import-bank">
    <ViewHeader :title="t('import_bank.title')" :parent-path="account.name" />
  </div>
</template>
