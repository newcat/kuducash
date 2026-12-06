import '@fontsource-variable/inter'
import './design-system/tokens/index.css'
import { VueQueryPlugin } from '@tanstack/vue-query'
import { createPinia } from 'pinia'
import { createApp, watch } from 'vue'
import App from './App.vue'
import { clientKey, createClient } from './api'
import { createQueryClient } from './api/queries'
import { createOcashI18n, setLanguage } from './i18n'
import { createPlatform, platformKey } from './platform'
import { createOcashRouter, installShellGuards } from './shell/router'
import { useShellStore } from './stores/shell'
import { usePrefsStore } from './stores/prefs'

const app = createApp(App)
const platform = createPlatform()
const pinia = createPinia()
app.use(pinia)
const prefs = usePrefsStore(pinia)
prefs.preferred = platform.preferredLocales()
const i18n = createOcashI18n(prefs.language)
setLanguage(i18n, prefs.language)
watch(
  () => prefs.language,
  (language) => {
    setLanguage(i18n, language)
  },
)
app.use(i18n)
const client = createClient()
app.provide(clientKey, client)
app.provide(platformKey, platform)
app.use(VueQueryPlugin, { queryClient: createQueryClient() })
const router = createOcashRouter()
const shell = useShellStore(pinia)
shell.attach(client, router)
installShellGuards(router, shell, platform.mode)
void shell.boot()
app.use(router)
app.mount('#app')
