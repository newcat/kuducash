import type { LastPriceDto, PriceOutcomeDto } from '@/api/generated/types'
import type { RowState } from './fetch-run'

/**
 * The "no rate" hint of FEAT-PRICE-PROVIDERS 4.6: a fetched price in another currency than the
 * row's, and the refreshed row has no Last price or a stale one, so there is no (fresh) path
 * from the fetched currency to the row currency.
 */
export function showsRateHint(
  outcome: PriceOutcomeDto,
  rowCurrency: string,
  last: Pick<LastPriceDto, 'stale'> | null,
): boolean {
  return (
    outcome.kind === 'fetched' && outcome.currency !== rowCurrency && (last === null || last.stale)
  )
}

/** Whether a row's state is a failure the user can open the provider for. */
export function opensProvider(state: RowState): boolean {
  if (state.kind === 'failed') return true
  if (state.kind !== 'done') return false
  return state.outcome.kind !== 'fetched' && state.outcome.kind !== 'no_provider'
}
