<script setup lang="ts">
import { useRouter } from 'vue-router'
import { useFailureReport } from '@/shell/session'
import { startStatementImport } from './commands'
import { useTargetAccountDialog } from './dialog'
import TargetAccountDialog from './TargetAccountDialog.vue'

/** Renders the target account dialog the store asks for (FEAT-IMPORT-BANK 1.2). */
const store = useTargetAccountDialog()
const router = useRouter()
const report = useFailureReport()

function choose(accountId: string) {
  const source = store.source
  store.close()
  void startStatementImport({
    router,
    accountId,
    ...(source ? { source } : {}),
    ask: () => undefined,
  }).catch(report)
}
</script>

<template>
  <TargetAccountDialog v-if="store.open" @choose="choose" @close="store.close()" />
</template>
