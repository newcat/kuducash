<script setup lang="ts">
import { computed, nextTick, onMounted, ref, toRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, CommodityDto, RegisterQueryDto, SignModeDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import { handledByOpenList } from '@/design-system/components/menu'
import type { UiLanguage } from '@/i18n/locale'
import { useRegisterSession } from '@/stores/register-session'
import EntryFields from './EntryFields.vue'
import { useEntry } from './use-entry'

/** The entry row (FEAT-REGISTER 5; M7b plan decision 9): a form region outside the grid. */
const props = defineProps<{
  register: AccountDto
  accounts: readonly AccountDto[]
  scope: ReadonlySet<string>
  query: RegisterQueryDto
  sign: SignModeDto
  showNumber: boolean
  expert: boolean
  language: UiLanguage
  commodityOf: (account: string) => CommodityDto | undefined
  currency: CommodityDto | undefined
  quickFill: boolean
}>()
const i18n = useI18n()
const { t } = i18n
const session = useRegisterSession()

const entry = useEntry({
  register: toRef(props, 'register'),
  query: toRef(props, 'query'),
  sign: toRef(props, 'sign'),
  commodityOf: (a) => props.commodityOf(a),
  currency: toRef(props, 'currency'),
})
const fields = ref<{ focusDescription: () => void; focusAmount: () => void } | null>(null)
const root = ref<HTMLElement | null>(null)

async function focus() {
  await nextTick()
  fields.value?.focusDescription()
}

async function save() {
  const r = await entry.save()
  if (r === 'saved') await focus()
}
async function onPick(description: string) {
  if (await entry.quickfill(description)) {
    await nextTick()
    fields.value?.focusAmount()
  }
}
function discard() {
  entry.discard()
}

/** Enter saves and Esc discards from any field, unless an open list took the key (§5.5). */
function onKeydown(e: KeyboardEvent) {
  if (e.defaultPrevented || handledByOpenList(e) || e.isComposing) return
  const target = e.target instanceof Element ? e.target : null
  const button = target?.closest('button')
  if (e.key === 'Enter' && !(button && button.getAttribute('role') !== 'radio')) {
    e.preventDefault()
    void save()
  } else if (e.key === 'Escape') {
    e.preventDefault()
    discard()
  }
}

const coreMessage = computed(() => {
  const err = entry.coreError.value
  return err === null
    ? null
    : presentError(
        err,
        (k, p) => t(k, p ?? {}),
        (k) => i18n.te(k),
      ).message
})

// `N` from elsewhere arrives here once the register is shown (M7b plan decision 12).
onMounted(() => {
  watch(
    () => session.pendingNew,
    (pending) => {
      if (pending && session.takeNew()) void focus()
    },
    { immediate: true },
  )
})

defineExpose({
  focus,
  save,
  discard,
  dirty: () => entry.dirty.value,
  /** Whether focus is in this row, where Enter and Esc are its own. */
  hasFocus: () => root.value?.contains(document.activeElement) ?? false,
})
</script>

<template>
  <section
    ref="root"
    class="entry-row"
    role="group"
    :aria-label="t('register.entry.label')"
    data-entry-editor
    @keydown="onKeydown"
  >
    <EntryFields
      ref="fields"
      :form="entry.form.value"
      :register="register"
      :accounts="accounts"
      :scope="scope"
      :show-number="showNumber"
      :expert="expert"
      :language="language"
      :errors="entry.errors.value"
      :warning="entry.warning.value"
      :commodity-of="commodityOf"
      :currency="currency"
      :security="entry.security.value"
      :needs-converted="entry.needsConverted"
      :quick-fill="quickFill"
      @pick="onPick"
      @update:form="(f) => (entry.form.value = f)"
    />
    <OButton variant="secondary" :pending="entry.saving.value" @click="save">{{
      t('register.entry.save')
    }}</OButton>
    <OInlineMessage v-if="coreMessage" tone="danger">{{ coreMessage }}</OInlineMessage>
  </section>
</template>

<style scoped>
.entry-row {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--o-space-3);
  padding: var(--o-space-3);
  margin-block: var(--o-space-3);
  border: 1px solid var(--o-color-border-subtle);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface-raised);
}
</style>
