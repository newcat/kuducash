<script setup lang="ts">
import { Check } from '@lucide/vue'
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { TemplateKeyDto, TemplateNodeDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import KIcon from '@/design-system/components/KIcon.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'

/**
 * Step 4, "Categories" (FEAT-BOOK-CREATE 2): a starter template with a checkbox per
 * category, created as one command. Names come from the catalog in the UI language
 * (FEAT-BOOK-CREATE 3.1).
 */
const emit = defineEmits<{ done: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()

type Choice = TemplateKeyDto | 'none'
const choice = ref<Choice>('everyday')
const options = computed(() => [
  { value: 'everyday' as const, label: t('setup.categories.everyday') },
  { value: 'minimal' as const, label: t('setup.categories.minimal') },
  {
    value: 'none' as const,
    label: t('setup.categories.none'),
    description: t('setup.categories.none_text'),
  },
])

const templates = new Map<TemplateKeyDto, TemplateNodeDto[]>()
const nodes = ref<TemplateNodeDto[]>([])
const loading = ref(false)
const unchecked = ref(new Set<string>())
const error = ref<string | null>(null)
const pending = ref(false)
const focused = ref<string | null>(null)

const nameOf = (slug: string) => t(`template.category.${slug}`)
const translate = (k: string, p?: Record<string, string>) => t(k, p ?? {})

async function load(key: Choice): Promise<void> {
  unchecked.value = new Set()
  error.value = null
  if (key === 'none') {
    nodes.value = []
    return
  }
  const known = templates.get(key)
  if (known) {
    nodes.value = known
    return
  }
  loading.value = true
  try {
    const r = await client.call('starter_template', { template: key })
    templates.set(key, r.nodes)
    if (choice.value === key) nodes.value = r.nodes
  } catch (e) {
    error.value = presentError(KuduCashError.from(e), translate, (k) => i18n.te(k)).message
  } finally {
    loading.value = false
  }
}
watch(choice, load, { immediate: true })

const childrenOf = (slug: string) => nodes.value.filter((n) => n.parent === slug)
const isChecked = (n: TemplateNodeDto) => !unchecked.value.has(n.slug)

/** Unchecking a parent unchecks its children; checking a child checks its parent. */
function toggle(n: TemplateNodeDto): void {
  const next = new Set(unchecked.value)
  if (isChecked(n)) {
    next.add(n.slug)
    for (const c of childrenOf(n.slug)) next.add(c.slug)
  } else {
    next.delete(n.slug)
    if (n.parent) next.delete(n.parent)
  }
  unchecked.value = next
}

const groups = computed(() =>
  (['income', 'expense'] as const)
    .map((cls) => ({
      cls,
      label: t(cls === 'income' ? 'setup.categories.income' : 'setup.categories.spending'),
      items: nodes.value.filter((n) => n.class === cls),
    }))
    .filter((g) => g.items.length > 0),
)
const order = computed(() => groups.value.flatMap((g) => g.items))
/** Each tree has one tab stop: its last focused item, else its first (roving tabindex). */
function tabStop(items: readonly TemplateNodeDto[]): string | null {
  return items.find((n) => n.slug === focused.value)?.slug ?? items[0]?.slug ?? null
}

async function moveFocus(from: TemplateNodeDto, by: number): Promise<void> {
  const list = order.value
  const at = list.findIndex((n) => n.slug === from.slug) + by
  const to = list[Math.max(0, Math.min(list.length - 1, at))]
  if (!to) return
  focused.value = to.slug
  await nextTick()
  document.getElementById(itemId(to.slug))?.focus()
}

function onItemKeydown(e: KeyboardEvent, n: TemplateNodeDto): void {
  if (e.key === ' ') {
    e.preventDefault()
    toggle(n)
  } else if (e.key === 'ArrowDown') {
    e.preventDefault()
    void moveFocus(n, 1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    void moveFocus(n, -1)
  }
}
const itemId = (slug: string) => `setup-category-${slug}`

async function submit(): Promise<void> {
  if (pending.value) return
  const key = choice.value
  const chosen = key === 'none' ? [] : nodes.value.filter(isChecked)
  if (key === 'none' || chosen.length === 0) {
    emit('done')
    return
  }
  pending.value = true
  error.value = null
  try {
    await client.call('set_up_categories', {
      template: key,
      categories: chosen.map((n) => ({ slug: n.slug, name: nameOf(n.slug) })),
    })
    emit('done')
  } catch (e) {
    error.value = presentError(KuduCashError.from(e), translate, (k) => i18n.te(k)).message
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <form class="categories" novalidate @submit.prevent="submit">
    <div class="categories__body">
      <KRadioGroup v-model="choice" :options="options" :label="t('setup.categories.title')" />
      <div class="categories__preview">
        <KSkeleton v-if="loading" :rows="6" />
        <template v-else>
          <div v-for="g in groups" :key="g.cls" class="categories__group">
            <h3 :id="`setup-categories-${g.cls}`" class="categories__heading">{{ g.label }}</h3>
            <ul role="tree" class="categories__tree" :aria-labelledby="`setup-categories-${g.cls}`">
              <li
                v-for="n in g.items"
                :id="itemId(n.slug)"
                :key="n.slug"
                role="treeitem"
                class="categories__item"
                :class="{ 'categories__item--child': n.parent !== null }"
                :aria-level="n.parent === null ? 1 : 2"
                :aria-checked="isChecked(n) ? 'true' : 'false'"
                :tabindex="tabStop(g.items) === n.slug ? 0 : -1"
                @click="toggle(n)"
                @focus="focused = n.slug"
                @keydown="onItemKeydown($event, n)"
              >
                <span class="categories__box" :data-checked="isChecked(n) ? 'true' : undefined">
                  <KIcon v-if="isChecked(n)" :icon="Check" />
                </span>
                {{ nameOf(n.slug) }}
              </li>
            </ul>
          </div>
        </template>
      </div>
    </div>
    <div aria-live="polite">
      <KInlineMessage v-if="error" tone="danger">{{ error }}</KInlineMessage>
    </div>
    <slot name="actions" :pending="pending" />
  </form>
</template>

<style scoped>
.categories {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.categories__body {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-5);
}
.categories__preview {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.categories__heading {
  margin: 0 0 var(--k-space-2);
  font-size: var(--k-text-body);
  font-weight: var(--k-weight-semibold);
}
.categories__tree {
  margin: 0;
  padding: 0;
  list-style: none;
}
.categories__item {
  display: flex;
  gap: var(--k-space-2);
  align-items: center;
  padding-block: var(--k-space-1);
  cursor: pointer;
}
.categories__item--child {
  padding-inline-start: var(--k-space-5);
}
.categories__box {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  inline-size: var(--k-icon-md);
  block-size: var(--k-icon-md);
  border: 1px solid var(--k-color-border-strong);
  border-radius: var(--k-radius-sm);
}
.categories__box[data-checked] {
  background: var(--k-color-accent);
  border-color: var(--k-color-accent);
  color: var(--k-color-on-accent);
}
</style>
