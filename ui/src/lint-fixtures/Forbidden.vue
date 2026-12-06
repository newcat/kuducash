<!-- Test input for src/lint.test.ts: v-html is forbidden (NFR-SECURITY AC17). -->
<script setup lang="ts">
defineProps<{ html: string }>()
</script>

<template>
  <div v-html="html" />
</template>
