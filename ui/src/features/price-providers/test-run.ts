import { onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'
import type { TestPriceProviderRequest, TestRunDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { newRunId } from './run-id'

/**
 * One test run at a time, shared by the editor's panel and the Online price dialog
 * (FEAT-PRICE-PROVIDERS 3.4, 5.2). It saves nothing. Stop cancels the run at the core and
 * drops its answer; so does leaving the view.
 */
export function useTestRun() {
  const i18n = useI18n()
  const client = useClient()
  const running = ref(false)
  const result = ref<TestRunDto | null>(null)
  const failure = ref('')
  /** The id of the run whose answer counts; null once it was stopped or replaced. */
  let current: string | null = null

  /** Runs once with a fresh id; resolves to the answer, or null if it failed or was stopped. */
  async function run(
    request: Omit<TestPriceProviderRequest, 'run_id'>,
  ): Promise<TestRunDto | null> {
    if (running.value) return null
    const runId = newRunId()
    current = runId
    running.value = true
    result.value = null
    failure.value = ''
    try {
      const answer = await client.call(
        'test_price_provider',
        { ...request, run_id: runId },
        { background: true },
      )
      if (current !== runId) return null
      result.value = answer
      return answer
    } catch (e) {
      if (current !== runId) return null
      const err = KuduCashError.from(e)
      // A cancelled run was asked for; its answer is dropped without a word.
      if (err.code !== 'price_run.cancelled')
        failure.value = presentError(
          err,
          (k, p) => i18n.t(k, p ?? {}),
          (k) => i18n.te(k),
        ).message
      return null
    } finally {
      if (current === runId) {
        current = null
        running.value = false
      }
    }
  }

  function stop(): void {
    const runId = current
    if (runId === null) return
    current = null
    running.value = false
    void client
      .call('cancel_price_run', { run_id: runId }, { background: true })
      .catch(() => undefined)
  }
  onBeforeUnmount(stop)

  return { running, result, failure, run, stop }
}

/**
 * The default of "Price in" (FEAT-PRICES 3.5): the commodity's row currency, otherwise the
 * book's default currency (`fallback`). Null when that is the commodity itself, which can't be
 * priced in itself (DOM-PRICE-PROVIDER 3.4).
 */
export async function defaultPriceIn(
  client: KuduCashClient,
  commodity: string,
  today: string,
  fallback: string | null,
): Promise<string | null> {
  let currency = fallback
  try {
    currency = (
      await client.call('price_update_row', { commodity, date: today }, { background: true })
    ).currency
  } catch {
    // No row for this commodity: the fallback stands.
  }
  return currency === commodity ? null : currency
}
