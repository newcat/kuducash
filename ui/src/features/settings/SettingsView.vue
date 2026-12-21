<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterLink, useRoute } from 'vue-router'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KField from '@/design-system/components/KField.vue'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import KSwitch from '@/design-system/components/KSwitch.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { resolveFormats } from '@/i18n/locale'
import { localToday } from '@/api/queries'
import { usePlatform } from '@/platform/platform'
import ProtectionSection from '@/features/protection/ProtectionSection.vue'
import ProviderListView from '@/features/price-providers/ProviderListView.vue'
import StartingBalancesSection from './StartingBalancesSection.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { usePrefsStore, type Prefs } from '@/stores/prefs'
import { FORMAT_LOCALES, localeName } from './locales'

/** Settings (UX-APP-SHELL 12): Preferences, Book with its Protection subsection (M6a), and Price providers. */
const { t } = useI18n()
const route = useRoute()
const section = computed(() =>
  route.path === '/settings/price-providers'
    ? 'price-providers'
    : route.params.section === 'book'
      ? 'book'
      : 'preferences',
)
const prefs = usePrefsStore()
const platform = usePlatform()
const format = useFormat()

// Every field writes through at once: there is no Save (UX-PRINCIPLES P5).
function pref<K extends keyof Prefs>(key: K) {
  return computed<Prefs[K]>({
    get: () => prefs.prefs[key],
    set: (v) => {
      prefs.set(key, v)
    },
  })
}
const theme = pref('theme')
const density = pref('density')
const expert = pref('expert')
const language = pref('language')
const formats = pref('formats')
const dateFormat = pref('dateFormat')
const firstDay = pref('firstDay')
const singleKey = pref('singleKeyShortcuts')
const quickFill = pref('quickFill')
const categoryTotals = pref('categoryTotals')
const LOCK_MINUTES = [0, 5, 15, 30, 60] as const
const lockAfter = computed<string>({
  get: () => String(prefs.prefs.lockAfterMinutes),
  set: (v) => {
    prefs.set('lockAfterMinutes', LOCK_MINUTES.find((n) => String(n) === v) ?? 0)
  },
})

const formatOptions = computed(() => {
  const ui = prefs.language
  const system = resolveFormats('system', prefs.preferred)
  return [
    { value: 'system', label: t('settings.formats.system', { name: localeName(system, ui) }) },
    ...FORMAT_LOCALES.map((tag) => ({ value: tag, label: localeName(tag, ui), hint: tag })),
  ]
})

// The live example line: an amount, a short date and the weekday (NFR-I18N UX notes).
const example = computed(() => {
  const ctx = format.value
  const today = localToday()
  const currency = ctx.defaultCurrency ?? 'EUR'
  const money = formatMoney('1234.50', { kind: 'currency', code: currency, scale: 2 }, ctx)
  const [y, m, d] = today.split('-').map(Number) as [number, number, number]
  const weekday = new Intl.DateTimeFormat(ctx.formats, { weekday: 'long', timeZone: 'UTC' }).format(
    new Date(Date.UTC(y, m - 1, d)),
  )
  return `${money} · ${formatDate(today, ctx, 'short')} · ${weekday}`
})
</script>

<template>
  <ViewHeader :title="t('shell.settings')" />
  <div class="settings">
    <nav class="settings__sections" :aria-label="t('settings.sections')">
      <RouterLink
        to="/settings/preferences"
        class="settings__section"
        :aria-current="section === 'preferences' ? 'page' : undefined"
      >
        {{ t('settings.section.preferences') }}
      </RouterLink>
      <RouterLink
        to="/settings/book"
        class="settings__section"
        :aria-current="section === 'book' ? 'page' : undefined"
      >
        {{ t('settings.section.book') }}
      </RouterLink>
      <RouterLink
        to="/settings/price-providers"
        class="settings__section"
        :aria-current="section === 'price-providers' ? 'page' : undefined"
      >
        {{ t('settings.section.price_providers') }}
      </RouterLink>
    </nav>
    <section
      v-if="section === 'book'"
      class="settings__body settings__body--wide"
      :aria-label="t('settings.section.book')"
    >
      <ProtectionSection />
      <StartingBalancesSection />
    </section>
    <section
      v-else-if="section === 'price-providers'"
      class="settings__body settings__body--wide"
      :aria-label="t('settings.section.price_providers')"
    >
      <ProviderListView />
    </section>
    <section v-else class="settings__body" :aria-label="t('settings.section.preferences')">
      <p class="settings__intro">{{ t('settings.preferences.intro') }}</p>
      <KRadioGroup
        v-model="theme"
        :label="t('settings.theme.label')"
        :options="[
          { value: 'system', label: t('settings.theme.system') },
          { value: 'light', label: t('settings.theme.light') },
          { value: 'dark', label: t('settings.theme.dark') },
        ]"
      />
      <KRadioGroup
        v-model="density"
        :label="t('settings.density.label')"
        :options="[
          { value: 'comfortable', label: t('settings.density.comfortable') },
          { value: 'compact', label: t('settings.density.compact') },
        ]"
      />
      <KSwitch
        v-model="expert"
        :label="t('settings.expert.label')"
        :description="t('settings.expert.description')"
      />
      <KField :label="t('settings.language.label')">
        <KSelect
          v-model="language"
          :label="t('settings.language.label')"
          :options="[
            { value: 'system', label: t('settings.language.system') },
            { value: 'en', label: 'English' },
            { value: 'de', label: 'Deutsch' },
          ]"
        />
      </KField>
      <KField :label="t('settings.formats.label')">
        <KCombobox
          v-model="formats"
          :label="t('settings.formats.label')"
          :options="formatOptions"
        />
        <p class="settings__example">
          <span>{{ t('settings.formats.example') }}:</span>
          <span data-testid="formats-example">{{ example }}</span>
        </p>
      </KField>
      <KField :label="t('settings.date_format.label')">
        <KSelect
          v-model="dateFormat"
          :label="t('settings.date_format.label')"
          :options="[
            { value: 'region', label: t('settings.date_format.region') },
            { value: 'iso', label: t('settings.date_format.iso', { example: '2026-11-28' }) },
          ]"
        />
      </KField>
      <KField :label="t('settings.first_day.label')">
        <KSelect
          v-model="firstDay"
          :label="t('settings.first_day.label')"
          :options="[
            { value: 'region', label: t('settings.first_day.region') },
            { value: 'monday', label: t('settings.first_day.monday') },
            { value: 'sunday', label: t('settings.first_day.sunday') },
          ]"
        />
      </KField>
      <KRadioGroup
        v-model="categoryTotals"
        :label="t('settings.category_totals.label')"
        :options="[
          { value: 'this_month', label: t('settings.category_totals.this_month') },
          { value: 'this_year', label: t('settings.category_totals.this_year') },
          {
            value: 'none',
            label: t('settings.category_totals.none'),
            description: t('settings.category_totals.none_description'),
          },
        ]"
      />
      <KSwitch
        v-model="singleKey"
        :label="t('settings.single_key.label')"
        :description="t('settings.single_key.description')"
      />
      <KSwitch
        v-model="quickFill"
        :label="t('settings.quick_fill.label')"
        :description="t('settings.quick_fill.description')"
      />
      <KField
        v-if="platform.mode === 'desktop'"
        :label="t('settings.lock_after.label')"
        :hint="t('settings.lock_after.description')"
      >
        <KSelect
          v-model="lockAfter"
          :label="t('settings.lock_after.label')"
          :options="[
            { value: '0', label: t('settings.lock_after.never') },
            ...[5, 15, 30, 60].map((n) => ({
              value: String(n),
              label: t('settings.lock_after.minutes', { n: String(n) }),
            })),
          ]"
        />
      </KField>
    </section>
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  gap: var(--k-space-7);
  padding: var(--k-space-6);
}
.settings__sections {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: var(--k-space-1);
  inline-size: calc(var(--k-space-9) * 3);
}
.settings__section {
  padding: var(--k-space-2) var(--k-space-3);
  border-radius: var(--k-radius-sm);
  color: var(--k-color-text);
  text-decoration: none;
}
.settings__section[aria-current='page'] {
  background: var(--k-color-surface-selected);
  font-weight: var(--k-weight-semibold);
}
.settings__section:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
.settings__body {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-6);
  inline-size: 100%;
  max-inline-size: calc(var(--k-space-9) * 9);
}
/* The book section holds a table: let it use all the room next to the section list. */
.settings__body--wide {
  flex: 1;
  min-inline-size: 0;
  max-inline-size: none;
}
.settings__intro,
.settings__example {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.settings__example {
  display: flex;
  gap: var(--k-space-2);
}
@media (max-width: 767px) {
  .settings {
    flex-direction: column;
    gap: var(--k-space-5);
  }
}
</style>
