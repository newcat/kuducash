import '@fontsource-variable/inter'
import './design-system/tokens/index.css'
import { VueQueryPlugin } from '@tanstack/vue-query'
import { createPinia } from 'pinia'
import { createApp } from 'vue'
import App from './App.vue'
import { clientKey, createClient } from './api'
import { createQueryClient } from './api/queries'
import { createKuduCashI18n, setLanguage } from './i18n'
import { createPlatform, platformKey } from './platform'
import { createKuduCashRouter, installShellGuards } from './shell/router'
import { useConnectionStore } from './stores/connection'
import { useShellStore } from './stores/shell'
import { installPrefsEffects, usePrefsStore } from './stores/prefs'

const app = createApp(App)
const pinia = createPinia()
app.use(pinia)
// A failed request marks the server unreachable at once (UX-APP-SHELL 11.2).
const client = createClient((up) => {
  const connection = useConnectionStore(pinia)
  if (up) connection.up()
  else connection.down()
})
// The translator is only read once the app runs, after i18n exists.
const platform = createPlatform(client, (key) => i18n.global.t(key))
const prefs = usePrefsStore(pinia)
prefs.preferred = platform.preferredLocales()
// Theme and density apply before the first render; boot.js already set them for first paint.
installPrefsEffects(prefs)
const i18n = createKuduCashI18n(prefs.language)
setLanguage(i18n, prefs.language)
app.use(i18n)
app.provide(clientKey, client)
app.provide(platformKey, platform)
app.use(VueQueryPlugin, { queryClient: createQueryClient() })
const router = createKuduCashRouter()
const shell = useShellStore(pinia)
shell.attach(client, router)
installShellGuards(router, shell, platform.mode)
void shell.boot()
app.use(router)
app.mount('#app')
