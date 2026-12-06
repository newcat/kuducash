<script setup lang="ts">
import { RouterView, useRoute } from 'vue-router'
import AppShell from './shell/AppShell.vue'

const route = useRoute()
</script>

<template>
  <RouterView v-if="route.meta.bare" />
  <AppShell v-else />
</template>
