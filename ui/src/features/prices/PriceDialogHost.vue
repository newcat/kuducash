<script setup lang="ts">
import { usePriceDialog } from './dialog'
import PriceDialog from './PriceDialog.vue'

/** Renders the dialog the store asks for (FEAT-PRICES 5). One host in the shell, never stacked. */
const store = usePriceDialog()
</script>

<template>
  <PriceDialog
    v-if="store.request"
    :key="store.request.mode === 'edit' ? store.request.row.price.id : 'add'"
    :request="store.request"
    @close="store.close()"
  />
</template>
