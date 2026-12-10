import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref, shallowRef, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { useClient } from '@/api'
import type { OcashError } from '@/api/errors'
import type {
  AccountDto,
  CommodityDto,
  RegisterQueryDto,
  SignModeDto,
  TransactionDto,
  TransactionEditDto,
} from '@/api/generated/types'
import { localToday, useOcashMutation } from '@/api/queries'
import { useToast } from '@/design-system/components/toast'
import { useRegisterFilters } from '@/stores/register-filters'
import { useRegisterSession } from '@/stores/register-session'
import {
  applyQuickfill,
  expertDraft,
  isSplit,
  openSplit as openSplitForm,
  toExpert,
  type ExpertState,
  isDirty,
  newForm,
  touchesReconciled,
  toDto,
  validate,
  touch,
  withSpare,
  type Direction,
  type EntryFormState,
  type FieldError,
} from './entry-form'
import { createCategoryClass, defaultDirection } from './entry-options'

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
  /** A commodity by its id. */
  commodity: (id: string) => CommodityDto | undefined
  /** The transaction currency of a new entry (§5.6). */
  currency: Ref<CommodityDto | undefined>
  /**
   * A new transaction's splits in the register's account are saved as cleared, in the same
   * command (FEAT-RECONCILE 5.1, M7d decision 8): the reconcile view's entry row.
   */
  cleared?: Ref<boolean>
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
  /** An edited transaction has a Reconciled split in this account (entry_form, §10.5). */
  const reconciled = ref(false)
  /** An edit's transaction as stored: Edit splits keeps its ids, states, actions and notes. */
  const stored = shallowRef<TransactionDto | null>(null)
  /** What the last save committed: the edit row reads reconciled_split_changed from it. */
  const lastCommit = shallowRef<TransactionEditDto | null>(null)
  /** The plain split editor was opened (it stays open while it has one line, §7.2). */
  const splitOpen = ref(false)
  /** The expert split editor's state, while it is open (§7.3). */
  const expertState = ref<ExpertState | null>(null)
  const splitting = computed<'plain' | 'expert' | null>(() => {
    if (expertState.value !== null) return 'expert'
    return splitOpen.value || isSplit(form.value) ? 'plain' : null
  })
  // Removing lines down to one collapses the editor to the simple row (§7.5).
  watch(
    () => form.value.lines.length,
    (n) => {
      if (n === 1) splitOpen.value = false
    },
  )

  /** The form's transaction currency: an edit's or a copy's own, else a new entry's. */
  const currency = computed(() =>
    form.value.currency === null ? opts.currency.value : opts.commodity(form.value.currency),
  )
  const needsConverted = (account: string) => {
    const c = opts.commodityOf(account)
    const cur = currency.value
    return c !== undefined && cur !== undefined && c.id !== cur.id
  }
  /** The total is in another commodity than the transaction currency (shares, or USD). */
  const ownConverted = computed(() => needsConverted(form.value.account ?? opts.register.value.id))
  const check = () =>
    validate(form.value, {
      needsAccount: opts.register.value.placeholder,
      ownConverted: ownConverted.value,
      convertedCommodity: (a) => (needsConverted(a) ? (opts.commodityOf(a)?.symbol ?? '') : null),
      currencyCode: currency.value?.symbol ?? '',
    })
  const validation = computed(check)
  const errors = computed<Record<string, FieldError>>(() =>
    attempted.value ? validation.value.errors : {},
  )
  const warning = computed(() => validation.value.warning)
  const dirty = computed(() => expertState.value !== null || isDirty(initial.value, form.value))

  const mutation = useOcashMutation({
    mutationFn: (f: EntryFormState) =>
      client.call('save_entry', {
        cleared: opts.cleared?.value ?? false,
        form: toDto(f, { sign: opts.sign.value, ownConverted: ownConverted.value, needsConverted }),
      }),
  })

  function start(f?: EntryFormState) {
    const next = f ?? fresh()
    initial.value = next
    form.value = next
    attempted.value = false
    coreError.value = null
    reconciled.value = false
    lastCommit.value = null
    stored.value = null
    splitOpen.value = false
    expertState.value = null
  }

  /**
   * Starts from a stored state (an edit, a draft coming back, a duplicate): `initial` is what
   * Esc returns to, `form` what the fields show.
   */
  function load(
    init: EntryFormState,
    opts: {
      form?: EntryFormState
      attempted?: boolean
      reconciled?: boolean
      error?: OcashError | null
      stored?: TransactionDto | null
    } = {},
  ) {
    start(init)
    stored.value = opts.stored ?? null
    if (opts.form) form.value = opts.form
    attempted.value = opts.attempted ?? false
    reconciled.value = opts.reconciled ?? false
    coreError.value = opts.error ?? null
  }

  /** Opens the split editor: the expert one in expert mode (§7.1, M7b plan decision 10). */
  function openSplit() {
    const cur = currency.value
    if (opts.sign.value === 'expert' && cur !== undefined) {
      expertState.value = toExpert(form.value, cur.id, ownConverted.value, stored.value)
    } else {
      form.value = openSplitForm(form.value)
      splitOpen.value = true
    }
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
      defaultDirection: defaultDirection(opts.register.value),
    })
    return true
  }

  const expertMutation = useOcashMutation({
    mutationFn: async (v: {
      id: string | null
      state: ExpertState
      header: EntryFormState
      notes: string | null
    }) => {
      const built = expertDraft(v.state, v.header, needsConverted, v.notes)
      const tick = v.id === null && (opts.cleared?.value ?? false)
      const own = opts.register.value.id
      // The expert editor's own states stay; only open splits of this account are ticked.
      const draft = tick
        ? {
            ...built,
            splits: built.splits.map((sp) =>
              sp.account === own && sp.reconcile.kind === 'not_reconciled'
                ? { ...sp, reconcile: { kind: 'cleared' as const } }
                : sp,
            ),
          }
        : built
      if (v.id === null) {
        const r = await client.call('create_transaction', { draft })
        return { transaction: r.value, reconciled_split_changed: false }
      }
      return (await client.call('update_transaction', { id: v.id, draft })).value
    },
  })

  const createM = useOcashMutation({
    mutationFn: (v: { name: string; direction: Direction }) =>
      client.call('create_account', {
        draft: {
          name: v.name,
          class: createCategoryClass(opts.register.value, v.direction),
          kind: 'category',
          commodity: {
            kind: 'existing',
            id: currency.value?.id ?? opts.register.value.commodity,
          },
          parent: null,
          placeholder: false,
          hidden: false,
          code: null,
          description: null,
          notes: null,
          statement_ref: null,
        },
        starting_balance: null,
      }),
  })

  /**
   * "Create category '{name}'" (§5.7, M7b plan decision 14): a top-level category in the
   * transaction currency, its own command and history entry. Returns its id, or null.
   */
  async function createCategory(name: string, direction: Direction): Promise<string | null> {
    try {
      const done = await createM.mutateAsync({ name, direction })
      await queryClient.invalidateQueries()
      return done.value.id
    } catch (e) {
      coreError.value = e as OcashError
      return null
    }
  }

  /** Puts a category into the row's field (line null) or a split line's. */
  function setCategory(line: string | null, account: string) {
    const f = form.value
    const at = line === null ? 0 : f.lines.findIndex((l) => l.key === line)
    const lines = f.lines.map((l, i) => (i === at ? { ...l, account, convertedTouched: false } : l))
    form.value =
      line === null
        ? touch({ ...f, lines }, 'category')
        : withSpare(touch({ ...f, lines }, 'split'))
  }

  /** The direction a new category's class follows: the row's, or the line's (§5.7). */
  function directionOf(line: string | null): Direction {
    const l = line === null ? undefined : form.value.lines.find((x) => x.key === line)
    return l?.portion.direction ?? form.value.total.direction
  }

  /** Saves through the expert editor's drafts; the core checks the balance. */
  async function saveExpert(state: ExpertState): Promise<TransactionEditDto | null> {
    try {
      return await expertMutation.mutateAsync({
        id: form.value.transaction,
        state,
        header: form.value,
        notes: stored.value?.notes ?? null,
      })
    } catch (e) {
      coreError.value = e as OcashError
      return null
    }
  }

  /**
   * The save on its way: a second Enter (key repeat, a slow server) waits for it instead of
   * sending the same form again, which would store the transaction twice (final review).
   */
  let inFlight: Promise<SaveResult> | null = null
  function save(): Promise<SaveResult> {
    inFlight ??= send().finally(() => {
      inFlight = null
    })
    return inFlight
  }

  async function send(): Promise<SaveResult> {
    attempted.value = true
    coreError.value = null
    const saving = form.value
    let committed: { value: TransactionEditDto }
    if (expertState.value !== null) {
      const r = await saveExpert(expertState.value)
      if (r === null) return 'failed'
      committed = { value: r }
    } else {
      if (Object.keys(check().errors).length > 0) return 'invalid'
      try {
        committed = await mutation.mutateAsync(saving)
      } catch (e) {
        coreError.value = e as OcashError
        return 'failed'
      }
    }
    lastCommit.value = committed.value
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
    currency,
    ownConverted,
    needsConverted,
    saving: computed(() => mutation.isPending.value || expertMutation.isPending.value),
    splitting,
    expertState,
    unassigned: computed(() => coreError.value?.code === 'entry.unassigned'),
    reconciled,
    /** The edit changes what was reconciled: date, amount, account or splits (§10.5). */
    reconciledWarning: computed(
      () => reconciled.value && touchesReconciled(initial.value, form.value),
    ),
    lastCommit,
    stored,
    attempted,
    openSplit,
    start,
    load,
    createCategory,
    setCategory,
    directionOf,
    quickfill,
    save,
    discard,
  }
}

export type Entry = ReturnType<typeof useEntry>
