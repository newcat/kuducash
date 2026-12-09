<script setup lang="ts">
import type { AccountDto } from '@/api/generated/types'

/** The reconcile view (FEAT-RECONCILE 4); built in the next task. */
defineProps<{ account: AccountDto }>()
</script>

<template>
  <div class="reconcile" />
</template>
