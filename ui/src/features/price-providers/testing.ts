/** Shared fixtures of the price providers views' tests (FEAT-PRICE-PROVIDERS). */
import type { PriceProviderDto, PriceProviderRowDto } from '@/api/generated/types'

export const BANK_ROW: PriceProviderRowDto = {
  id: 'pp-bank',
  name: 'My bank',
  allowed_hosts: ['api.mybank.example', 'cdn.mybank.example'],
  securities: 3,
  currencies: 0,
  approved: true,
}

export function row(over: Partial<PriceProviderRowDto> = {}): PriceProviderRowDto {
  return { ...BANK_ROW, ...over }
}

/** A saved provider as the editor opens it. */
export function provider(over: Partial<PriceProviderDto> = {}): PriceProviderDto {
  return {
    id: 'pp-bank',
    name: 'My bank',
    source: 'function fetch(req)\nend\n',
    allowed_hosts: ['api.mybank.example'],
    approved: true,
    securities: 0,
    currencies: 0,
    uses: [],
    ...over,
  }
}
