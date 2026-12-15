import { defineStore } from 'pinia'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'

/** While down, the server is probed this often (UX-APP-SHELL 11.2). */
export const PROBE_MS = 2000

// Kept outside the state: pinia would unwrap the client, and a timer isn't state.
let client: KuduCashClient | null = null
let timer: ReturnType<typeof setInterval> | null = null
let offlineListener: (() => void) | null = null

function stopProbing() {
  if (timer !== null) clearInterval(timer)
  timer = null
}

/** Whether the KuduCash server answers (web mode, UX-APP-SHELL 11.2, AC21). */
export const useConnectionStore = defineStore('connection', {
  state: () => ({ online: true, since: null as number | null, rewriting: false }),
  getters: {
    /**
     * Editing is off while the server can't be reached, and while this tab rewrites the
     * book file (FEAT-BOOK-ENCRYPTION 7.2).
     */
    readOnly: (s): boolean => !s.online || s.rewriting,
    /** The error a blocked change reports. */
    blockedCode: (s): string => (s.rewriting ? 'app.book_busy' : 'client.offline'),
  },
  actions: {
    attach(c: KuduCashClient): void {
      client = c
      // The browser knows before any request fails (the probe then waits for the server).
      if (!offlineListener) {
        offlineListener = () => {
          this.down()
        }
        window.addEventListener('offline', offlineListener)
      }
    },
    detach(): void {
      stopProbing()
      client = null
      if (offlineListener) window.removeEventListener('offline', offlineListener)
      offlineListener = null
    },
    down(): void {
      if (this.online) {
        this.online = false
        this.since = Date.now()
      }
      if (timer === null && client) {
        timer = setInterval(() => {
          void this.retryNow()
        }, PROBE_MS)
      }
    },
    up(): void {
      stopProbing()
      this.online = true
      this.since = null
    },
    /** One probe; any answer from the server, even a session error, means it's reachable. */
    async retryNow(): Promise<void> {
      if (!client) return
      try {
        await client.call('session_status', {}, { background: true })
        this.up()
      } catch (e) {
        if (KuduCashError.from(e).code === 'client.network') return
        this.up()
      }
    },
  },
})
