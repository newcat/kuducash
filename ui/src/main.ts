import { VueQueryPlugin } from '@tanstack/vue-query'
import { createApp } from 'vue'
import App from './App.vue'
import { clientKey, createClient } from './api'
import { createQueryClient } from './api/queries'
import { createPlatform, platformKey } from './platform'

const app = createApp(App)
app.provide(clientKey, createClient())
app.provide(platformKey, createPlatform())
app.use(VueQueryPlugin, { queryClient: createQueryClient() })
app.mount('#app')
