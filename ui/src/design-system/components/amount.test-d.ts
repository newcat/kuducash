import { expectTypeOf } from 'vitest'
import { h } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import type { OAmountInputEmits } from './amount'
import OAmount from './OAmount.vue'

const eur: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }

// UX-DESIGN-SYSTEM-AC8, Review Focus 2: amounts are decimal strings, never numbers.
// @ts-expect-error value is a DecimalText string, never a number
h(OAmount, { value: 12.5, commodity: eur })
h(OAmount, { value: '12.50', commodity: eur })
expectTypeOf<OAmountInputEmits['update:modelValue']>().toEqualTypeOf<[value: string | null]>()
