import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref, shallowRef, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type {
  AccountDto,
  CommodityDto,
  RegisterQueryDto,
  SignModeDto,
  TransactionEditDto,
} from '@/api/generated/types'
import { localToday, useOcashMutation } from '@/api/queries'
import { useToast } from '@/design-system/components/toast'
import { useRegisterFilters } from '@/stores/register-filters'
import { useRegisterSession } from '@/stores/register-session'
import {
  applyQuickfill,
  isDirty,
  newForm,
  toDto,
  validate,
  type EntryFormState,
  type FieldError,
} from './entry-form'
import { defaultDirection } from './entry-options'

export type SaveResult = 'saved' | 'invalid' | 'failed'

/**
 * The register's entry form: its state, validation and saving (FEAT-REGISTER 5; M7b plan
 * decisions 7, 12, 15). The core turns the form into splits; this only sends it.
 */
export function useEntry(opts: {
  register: Ref<AccountDto>
  query: Ref<RegisterQueryDto>
  sign: Ref<SignModeDto>
  /** The commodity of an account, once commodities and accounts are loaded. */
  commodityOf: (account: string) => CommodityDto | undefined
  /** The transaction currency of a new entry (§5.6). */
  currency: Ref<CommodityDto | undefined>
}) {
  const client = useClient()
  const queryClient = useQueryClient()
  const router = useRouter()
  const session = useRegisterSession()
  const filters = useRegisterFilters()
  const toast = useToast()
  const { t } = useI18n()

  const fresh = (date?: string): EntryFormState =>
    newForm({
      account: opts.register.value.placeholder ? null : opts.register.value.id,
      date: date ?? session.lastDate[opts.register.value.id] ?? localToday(),
      defaultDirection: defaultDirection(opts.register.value),
    })

  const initial = shallowRef<EntryFormState>(fresh())
  const form = ref<EntryFormState>(initial.value) as Ref<EntryFormState>
  /** Errors show once the user tried to save, and then follow the fields (§5.9). */
  const attempted = ref(false)
  const coreError = ref<OcashError | null>(null)

  const security = computed(() => {
    const own = opts.commodityOf(opts.register.value.id)
    return own !== undefined && !own.is_currency
  })
  const needsConverted = (account: string) => {
    const c = opts.commodityOf(account)
    const currency = opts.currency.value
    return c !== undefined && currency !== undefined && c.id !== currency.id
  }
  const check = () =>
    validate(form.value, {
      needsAccount: opts.register.value.placeholder,
      security: security.value,
      convertedCommodity: (a) => (needsConverted(a) ? (opts.commodityOf(a)?.symbol ?? '') : null),
      currencyCode: opts.currency.value?.symbol ?? '',
    })
  const validation = computed(check)
  const errors = computed<Record<string, FieldError>>(() =>
    attempted.value ? validation.value.errors : {},
  )
  const warning = computed(() => validation.value.warning)
  const dirty = computed(() => isDirty(initial.value, form.value))

  const mutation = useOcashMutation({
    mutationFn: (f: EntryFormState) =>
      client.call('save_entry', {
        form: toDto(f, { sign: opts.sign.value, security: security.value, needsConverted }),
      }),
  })

  function start(f?: EntryFormState) {
    const next = f ?? fresh()
    initial.value = next
    form.value = next
    attempted.value = false
    coreError.value = null
  }

  /** Clears the form back to a fresh entry (Esc in the entry row). */
  function discard() {
    start()
  }

  async function hiddenByFilter(saved: TransactionEditDto) {
    if (opts.query.value.filter === null) return
    const id = saved.transaction.id
    const position = await client
      .call('register_position_of', { query: opts.query.value, transaction: id })
      .catch(() => 0)
    if (position !== null) return
    const register = opts.register.value.id
    toast.show({
      text: t('register.entry.hidden_by_filter'),
      action: {
        label: t('register.entry.show'),
        run: () => {
          filters.clear(register)
          void router.replace(`/accounts/${register}/transactions/${id}`)
        },
      },
    })
  }

  /**
   * Fills the form from the latest transaction with this description (FEAT-REGISTER 6.2),
   * keeping what the user already typed. Returns whether anything was filled.
   */
  async function quickfill(description: string): Promise<boolean> {
    const account = form.value.account
    if (account === null) return false
    const dto = await client
      .call('quickfill', { account, sign: opts.sign.value, description })
      .catch(() => null)
    // The user may have moved on to another description meanwhile.
    if (dto === null || form.value.description !== description) return false
    form.value = applyQuickfill(form.value, dto, {
      security: security.value,
      defaultDirection: defaultDirection(opts.register.value),
    })
    return true
  }

  async function save(): Promise<SaveResult> {
    attempted.value = true
    coreError.value = null
    if (Object.keys(check().errors).length > 0) return 'invalid'
    const saving = form.value
    let committed
    try {
      committed = await mutation.mutateAsync(saving)
    } catch (e) {
      coreError.value = e as OcashError
      return 'failed'
    }
    session.rememberDate(opts.register.value.id, saving.date)
    // A new entry starts over with the date kept (§5.5); no toast (UX-PRINCIPLES P3).
    if (saving.transaction === null) start(fresh(saving.date))
    await queryClient.invalidateQueries()
    await hiddenByFilter(committed.value)
    return 'saved'
  }

  return {
    form,
    initial,
    errors,
    warning,
    coreError,
    dirty,
    security,
    needsConverted,
    saving: computed(() => mutation.isPending.value),
    start,
    quickfill,
    save,
    discard,
  }
}

export type Entry = ReturnType<typeof useEntry>
