import type { DecimalText } from '@/api/generated/types'

/** The events of OAmountInput: a canonical decimal string, or null for an empty field. */
export interface OAmountInputEmits {
  'update:modelValue': [value: DecimalText | null]
}

/** UX-DESIGN-SYSTEM §3.3: how an amount is signed and tinted where it appears. */
export type AmountRole = 'flow' | 'balance' | 'headline' | 'expert'
