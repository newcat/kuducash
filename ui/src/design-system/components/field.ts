import type { ComputedRef, InjectionKey } from 'vue'

/** What KField gives its control, so label, hint and error are linked (UX-DESIGN-SYSTEM §11). */
export interface FieldContext {
  id: string
  describedBy: ComputedRef<string | undefined>
  invalid: ComputedRef<boolean>
}

export const fieldKey: InjectionKey<FieldContext> = Symbol('kuducash-field')
