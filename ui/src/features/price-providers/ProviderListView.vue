<script setup lang="ts">
import { Ellipsis, TriangleAlert } from '@lucide/vue'
import { computed, h, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { PriceProviderRowDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KContextMenu from '@/design-system/components/KContextMenu.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTable from '@/design-system/components/KTable.vue'
import type { MenuItem } from '@/design-system/components/menu'
import type { KColumn } from '@/design-system/components/table'
import { useConnectionStore } from '@/stores/connection'
import DeleteProviderDialog from './DeleteProviderDialog.vue'
import { usedByText, type Translate } from './present'
import { useProviders } from './queries'

/** Settings → Price providers (FEAT-PRICE-PROVIDERS 2). */
const { t } = useI18n()
const router = useRouter()
const connection = useConnectionStore()
const list = useProviders()
const rows = computed(() => list.data.value ?? [])
const tr: Translate = (key, params, plural) => t(key, params, plural)

const selected = ref<string | null>(null)
const deleting = ref<PriceProviderRowDto | null>(null)

const ADD = '/settings/price-providers/new'
const GUIDE = '/settings/price-providers/guide'
const editorPath = (id: string) => `/settings/price-providers/${encodeURIComponent(id)}`
function edit(r: PriceProviderRowDto): void {
  void router.push(editorPath(r.id))
}

function itemsFor(r: PriceProviderRowDto): MenuItem[] {
  return [
    {
      id: 'price_providers.edit',
      label: t('price_providers.row.edit'),
      run: () => {
        edit(r)
      },
    },
    {
      id: 'price_providers.delete',
      label: t('price_providers.row.delete'),
      danger: true,
      disabled: connection.readOnly,
      run: () => {
        deleting.value = r
      },
    },
  ]
}
const selectedRow = computed(() => rows.value.find((r) => r.id === selected.value) ?? null)
const contextItems = computed(() => (selectedRow.value ? itemsFor(selectedRow.value) : []))

const columns = computed<KColumn<PriceProviderRowDto>[]>(() => [
  {
    id: 'name',
    header: t('price_providers.columns.name'),
    minWidth: 'calc(var(--k-space-9) * 1.75)',
    cell: (r) => r.name,
  },
  {
    id: 'hosts',
    header: t('price_providers.columns.hosts'),
    minWidth: 'calc(var(--k-space-9) * 2)',
    cell: (r) => r.allowed_hosts.join(', '),
  },
  {
    id: 'used_by',
    header: t('price_providers.columns.used_by'),
    minWidth: 'calc(var(--k-space-9) * 1.5)',
    cell: (r) => usedByText(r, tr),
  },
  {
    id: 'status',
    header: t('price_providers.columns.status'),
    minWidth: 'calc(var(--k-space-9) * 2)',
    cell: (r) =>
      r.approved
        ? t('price_providers.status.approved')
        : h('span', { class: 'providers__attention' }, [
            h(KIcon, { icon: TriangleAlert, size: 'sm' }),
            t('price_providers.status.needs_approval'),
          ]),
  },
  {
    id: 'actions',
    header: t('price_providers.columns.actions'),
    width: 'calc(var(--k-space-9) * 1.5)',
    cell: (r) =>
      h(
        KMenu,
        { items: itemsFor(r), label: t('price_providers.row.actions', { name: r.name }) },
        {
          trigger: () =>
            h(KIconButton, {
              icon: Ellipsis,
              label: t('price_providers.row.actions', { name: r.name }),
            }),
        },
      ),
  },
])
</script>

<template>
  <section class="providers" aria-labelledby="price-providers-title">
    <header class="providers__head">
      <h2 id="price-providers-title" class="providers__title" tabindex="-1">
        {{ t('price_providers.title') }}
      </h2>
      <!-- The empty state offers both itself: each appears once (2.5). -->
      <div v-if="list.data.value?.length !== 0" class="providers__actions">
        <KLink :to="GUIDE">{{ t('price_providers.guide') }}</KLink>
        <KButton variant="primary" @click="router.push(ADD)">{{
          t('price_providers.add')
        }}</KButton>
      </div>
    </header>
    <KInlineMessage v-if="list.isError.value && !list.data.value" tone="danger">
      {{ t('price_providers.load_error') }}
      <template #action>
        <KButton @click="list.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="list.isPending.value" :rows="3" />
    <KEmptyState
      v-else-if="rows.length === 0"
      :title="t('price_providers.empty.title')"
      :text="t('price_providers.empty.text')"
    >
      <template #actions>
        <KButton variant="primary" @click="router.push(ADD)">{{
          t('price_providers.add')
        }}</KButton>
        <KLink :to="GUIDE">{{ t('price_providers.guide') }}</KLink>
      </template>
    </KEmptyState>
    <KContextMenu v-else :items="contextItems" :disabled="contextItems.length === 0">
      <KTable
        class="providers__table"
        :rows="rows"
        :columns="columns"
        :row-key="(r: PriceProviderRowDto) => r.id"
        :label="t('price_providers.label')"
        :selected="selected"
        @select="(key: string) => (selected = key)"
        @activate="edit"
      />
    </KContextMenu>
    <DeleteProviderDialog v-if="deleting" :provider="deleting" @close="deleting = null" />
  </section>
</template>

<style scoped>
.providers {
  display: flex;
  flex-direction: column;
  gap: var(--k-gap-stack);
}
.providers__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-4);
}
.providers__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
.providers__title:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
.providers__actions {
  display: flex;
  align-items: center;
  gap: var(--k-space-4);
}
.providers__table {
  max-block-size: calc(var(--k-row-height) * 12);
}
/* Long names, hosts and states wrap: nothing is cut off in a narrow window. */
.providers__table :deep(.k-table__header),
.providers__table :deep(.k-table__cell) {
  padding-block: var(--k-space-2);
  white-space: normal;
  overflow-wrap: anywhere;
}
:deep(.providers__attention) {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-2);
  color: var(--k-color-warning);
}
</style>
