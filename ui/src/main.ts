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
import { createOcashRouter } from './shell/router'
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
app.provide(clientKey, createClient())
app.provide(platformKey, platform)
app.use(VueQueryPlugin, { queryClient: createQueryClient() })
app.use(createOcashRouter())
app.mount('#app')
