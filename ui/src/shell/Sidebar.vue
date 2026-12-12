<script setup lang="ts">
import {
  BarChart3,
  Download,
  EllipsisVertical,
  LayoutDashboard,
  Search,
  Settings,
} from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterLink, useRoute } from 'vue-router'
import type { BookInfoDto } from '@/api/generated/types'
import OIcon from '@/design-system/components/OIcon.vue'
import OIconButton from '@/design-system/components/OIconButton.vue'
import OKbd from '@/design-system/components/OKbd.vue'
import OMenu from '@/design-system/components/OMenu.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { toMenuItem, useCommandRegistry } from '@/commands/registry'
import { usePlatform } from '@/platform/platform'
import { useShellStore } from '@/stores/shell'
import AccountTree from './AccountTree.vue'

/** The sidebar (UX-APP-SHELL 3.2), top to bottom: book menu, search, areas, tree, settings. */
const props = defineProps<{ book: BookInfoDto }>()
const emit = defineEmits<{ navigate: [] }>()
const { t } = useI18n()
const shell = useShellStore()
const registry = useCommandRegistry()
const platform = usePlatform()
// `/reports` redirects to a report, so the link is current for every report route.
const route = useRoute()

// The book menu reads the registry (UX-APP-SHELL 5.2); commands that don't apply aren't listed.
const bookItems = computed(() =>
  [
    'settings.open',
    'history.open',
    'prices.open',
    'book.lock',
    'book.lockEverywhere',
    'book.close',
  ].flatMap((id) => {
    const c = registry.byId(id)
    return c && c.available() ? [toMenuItem(c, platform, t)] : []
  }),
)
const unavailable = [{ id: 'import', icon: Download, label: 'shell.area.import' }] as const
</script>

<template>
  <nav
    class="sidebar"
    :aria-label="t('shell.sidebar')"
    @click="(e) => (e.target as Element).closest('a') && emit('navigate')"
  >
    <div class="sidebar__book">
      <span class="sidebar__book-name">{{ props.book.name }}</span>
      <OMenu :items="bookItems" :label="t('shell.book_menu', { name: props.book.name })">
        <template #trigger>
          <OIconButton
            class="sidebar__book-menu"
            :label="t('shell.book_menu', { name: props.book.name })"
            :icon="EllipsisVertical"
          />
        </template>
      </OMenu>
    </div>
    <button type="button" class="sidebar__search" @click="shell.paletteOpen = true">
      <OIcon :icon="Search" size="sm" />
      <span class="sidebar__search-text">{{ t('shell.search') }}</span>
      <OKbd shortcut="Mod+K" />
    </button>
    <ul class="sidebar__areas" :aria-label="t('shell.areas')">
      <li>
        <RouterLink to="/overview" class="sidebar__area" active-class="sidebar__area--current">
          <OIcon :icon="LayoutDashboard" size="sm" />{{ t('shell.area.overview') }}
        </RouterLink>
      </li>
      <li>
        <!-- Opens the report viewed last in this book (FEAT-REPORTS-BASIC 1.1); `/reports` redirects there. -->
        <RouterLink
          to="/reports"
          class="sidebar__area"
          :class="{ 'sidebar__area--current': route.path.startsWith('/reports') }"
        >
          <OIcon :icon="BarChart3" size="sm" />{{ t('shell.area.reports') }}
        </RouterLink>
      </li>
      <!-- Import is listed (UX-APP-SHELL 3.2.3) but unavailable until its spec. -->
      <li v-for="area in unavailable" :key="area.id">
        <OTooltip :text="t('shell.area_coming')">
          <button type="button" class="sidebar__area" aria-disabled="true">
            <OIcon :icon="area.icon" size="sm" />{{ t(area.label) }}
          </button>
        </OTooltip>
      </li>
    </ul>
    <AccountTree :book-id="props.book.book_id" />
    <RouterLink
      to="/settings"
      class="sidebar__area sidebar__settings"
      active-class="sidebar__area--current"
    >
      <OIcon :icon="Settings" size="sm" />{{ t('shell.settings') }}
    </RouterLink>
  </nav>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
  block-size: 100%;
  box-sizing: border-box;
  padding: var(--o-space-4) var(--o-space-3);
  background: var(--o-color-canvas);
}
/* The book name, with the book menu behind the icon button after it (UX-APP-SHELL 3.2.1). */
.sidebar__book {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  padding-inline-start: var(--o-control-padding-x);
}
.sidebar__book-name {
  flex: 1;
  min-inline-size: 0;
  font-weight: var(--o-weight-semibold);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sidebar__search {
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  min-block-size: var(--o-control-height);
  padding-inline: var(--o-space-3);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
  color: var(--o-color-text-muted);
  font: inherit;
  font-size: var(--o-text-sm);
  cursor: text;
}
.sidebar__search-text {
  flex: 1;
  min-inline-size: 0;
  /* Longer labels (German) wrap instead of being cut off (NFR-I18N-AC16). */
  overflow-wrap: anywhere;
  text-align: start;
}
.sidebar__areas {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-1);
  margin: 0;
  padding: 0;
  list-style: none;
}
.sidebar__area {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  inline-size: 100%;
  min-block-size: var(--o-row-height);
  padding-inline: var(--o-space-3);
  border: 0;
  border-radius: var(--o-radius-sm);
  background: transparent;
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-sm);
  text-decoration: none;
  cursor: pointer;
}
.sidebar__area:hover {
  background: var(--o-color-surface-hover);
}
.sidebar__area[aria-disabled='true'] {
  color: var(--o-color-text-muted);
  cursor: default;
}
.sidebar__area--current {
  background: var(--o-color-surface-selected);
  box-shadow: inset var(--o-space-1) 0 0 var(--o-color-accent);
}
.sidebar__search:focus-visible,
.sidebar__area:focus-visible {
  outline: var(--o-focus-ring);
  outline-offset: var(--o-focus-ring-offset);
}
.sidebar__settings {
  margin-block-start: auto;
}
@media (forced-colors: active) {
  .sidebar__area--current {
    outline: 1px solid Highlight;
  }
}
</style>
