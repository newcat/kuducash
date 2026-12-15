import { expectTypeOf } from 'vitest'
import { h } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import type { KAmountInputEmits } from './amount'
import KAmount from './KAmount.vue'

const eur: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }

// UX-DESIGN-SYSTEM-AC8, Review Focus 2: amounts are decimal strings, never numbers.
// @ts-expect-error value is a DecimalText string, never a number
h(KAmount, { value: 12.5, commodity: eur })
h(KAmount, { value: '12.50', commodity: eur })
expectTypeOf<KAmountInputEmits['update:modelValue']>().toEqualTypeOf<[value: string | null]>()
