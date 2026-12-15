import { cleanup, screen } from '@testing-library/vue'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { KuduCashError } from '@/api/errors'
import { createMockClient } from '@/api/mock'
import { useKuduCashMutation } from '@/api/queries'
import { fakeHttp } from '@/test/http-fake'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { useConnectionStore } from './connection'

const BANNER = 'Connection to the KuduCash server was lost. Trying again…'

describe('connection', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
    vi.useRealTimers()
  })

  it('UX-APP-SHELL-AC21: a network failure shows the banner at once, disables editing, and clears when the server answers', async () => {
    const http = fakeHttp(
      openBookHandlers({
        session_status: () => ({
          idle_seconds_left: 900,
          max_seconds_left: 3600,
          file_name: 'household.kuducash',
        }),
        lock: () => ({}),
      }),
      (up) => {
        const c = useConnectionStore()
        if (up) c.up()
        else c.down()
      },
    )
    const { router, queryClient } = await mountShell({ path: '/overview', client: http.client })
    const connection = useConnectionStore()
    expect(screen.queryByText(BANNER)).toBeNull()

    http.state.offline = true
    await queryClient.refetchQueries({ queryKey: ['accounts'] })
    await settle()
    expect(screen.getByText(BANNER)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Try now' })).toBeTruthy()
    expect(connection.readOnly).toBe(true)

    // Editing is refused without a request.
    const scope = effectScope()
    const mutation = scope.run(() =>
      useKuduCashMutation({ mutationFn: () => http.client.call('lock', {}) }, queryClient),
    )
    const before = http.state.fetches.length
    await expect(mutation?.mutateAsync()).rejects.toMatchObject({ code: 'client.offline' })
    expect(http.state.fetches.length).toBe(before)
    scope.stop()

    // Already loaded views still open.
    await router.push('/accounts/checking')
    await settle()
    expect(screen.getByRole('heading', { level: 1 }).textContent).toContain('Checking')

    http.state.offline = false
    await connection.retryNow()
    await settle()
    expect(screen.queryByText(BANNER)).toBeNull()
    expect(connection.readOnly).toBe(false)
  })

  it('UX-APP-SHELL-AC21: while down it probes every 2 s in the background', async () => {
    vi.useFakeTimers()
    setActivePinia(createPinia())
    let reachable = false
    const client = createMockClient({
      session_status: () => {
        if (!reachable) throw KuduCashError.network()
        return { idle_seconds_left: 900, max_seconds_left: 3600, file_name: 'household.kuducash' }
      },
    })
    const connection = useConnectionStore()
    connection.attach(client)
    connection.down()
    expect(connection.online).toBe(false)
    await vi.advanceTimersByTimeAsync(2000)
    expect(client.calls).toHaveLength(1)
    expect(connection.online).toBe(false)
    reachable = true
    await vi.advanceTimersByTimeAsync(2000)
    expect(client.calls).toHaveLength(2)
    expect(connection.online).toBe(true)
    await vi.advanceTimersByTimeAsync(10_000)
    expect(client.calls).toHaveLength(2)
  })

  it('a session error while probing still counts as reachable', async () => {
    setActivePinia(createPinia())
    const connection = useConnectionStore()
    connection.attach(
      createMockClient({
        session_status: () => {
          throw new KuduCashError('session.locked')
        },
      }),
    )
    connection.down()
    await connection.retryNow()
    expect(connection.online).toBe(true)
    connection.detach()
  })

  it("the browser's offline event marks the server unreachable at once", () => {
    setActivePinia(createPinia())
    const connection = useConnectionStore()
    connection.attach(createMockClient({}))
    window.dispatchEvent(new Event('offline'))
    expect(connection.online).toBe(false)
    connection.detach()
    connection.up()
    window.dispatchEvent(new Event('offline'))
    expect(connection.online).toBe(true)
  })
})
