<script setup lang="ts">
import { watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterView, useRoute } from 'vue-router'
import AppShell from './shell/AppShell.vue'
import { usePrefsStore } from './stores/prefs'

const route = useRoute()
const prefs = usePrefsStore()
const { locale } = useI18n({ useScope: 'global' })
// The UI language follows the preference live, with the document's lang (NFR-I18N-AC17).
watch(
  () => prefs.language,
  (language) => {
    locale.value = language
    document.documentElement.lang = language
  },
  { immediate: true },
)
</script>

<template>
  <RouterView v-if="route.meta.bare" />
  <AppShell v-else />
</template>
