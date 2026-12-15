<script setup lang="ts">
import { ref } from 'vue'
import KCheckbox from '../../components/KCheckbox.vue'
import KCombobox from '../../components/KCombobox.vue'
import KRadioGroup from '../../components/KRadioGroup.vue'
import KSelect from '../../components/KSelect.vue'
import KSwitch from '../../components/KSwitch.vue'
import KTabs from '../../components/KTabs.vue'

const lang = ref<'system' | 'en' | 'de'>('system')
const category = ref<string | null>('food')
const big = ref<string | null>(null)
const described = ref<string | null>('')
const withCreate = ref<string | null>(null)
const suggestions = ['REWE Markt', 'REWE City', 'Rent December']
const bigOptions = Array.from({ length: 500 }, (_, i) => ({
  value: `a${String(i)}`,
  label: `Account ${String(i)}`,
  depth: i % 3,
  path: ['', 'Assets', 'Assets › Banks'][i % 3] ?? '',
}))
const treeChoice = ref<string | null>('liability')
const treeOptions = [
  { value: 'expenses', label: 'Expenses', group: 'Categories', path: '', depth: 0, heading: true },
  {
    value: 'insurance',
    label: 'Insurance',
    group: 'Categories',
    path: 'Expenses',
    depth: 1,
    heading: true,
  },
  {
    value: 'household',
    label: 'Household',
    group: 'Categories',
    path: 'Expenses › Insurance',
    depth: 2,
  },
  {
    value: 'liability',
    label: 'Liability',
    group: 'Categories',
    path: 'Expenses › Insurance',
    depth: 2,
  },
  { value: 'tools', label: 'Tools', group: 'Categories', path: 'Expenses', depth: 1 },
  { value: 'wohnen', label: 'Wohnen', group: 'Categories', path: '', depth: 0, heading: true },
  { value: 'sonst-w', label: 'Sonstiges', group: 'Categories', path: 'Wohnen', depth: 1 },
  { value: 'freizeit', label: 'Freizeit', group: 'Categories', path: '', depth: 0, heading: true },
  { value: 'sonst-f', label: 'Sonstiges', group: 'Categories', path: 'Freizeit', depth: 1 },
]
const checked = ref<boolean | 'indeterminate'>(true)
const unchecked = ref<boolean | 'indeterminate'>(false)
const mixed = ref<boolean | 'indeterminate'>('indeterminate')
const theme = ref<'system' | 'light' | 'dark'>('system')
const compact = ref(false)
const expert = ref(true)
const tab = ref<'general' | 'appearance'>('general')
</script>

<template>
  <section class="gallery-section" data-section="Selection">
    <h2>Selection</h2>
    <section class="gallery-component" data-component="KSelect">
      <h3>KSelect</h3>
      <KSelect
        v-model="lang"
        label="Language"
        :options="[
          { value: 'system', label: 'System' },
          { value: 'en', label: 'English' },
          { value: 'de', label: 'Deutsch' },
        ]"
      />
    </section>
    <section class="gallery-component" data-component="KCombobox">
      <h3>KCombobox</h3>
      <div class="gallery-row">
        <KCombobox
          v-model="category"
          label="Category"
          :options="[
            { value: 'food', label: 'Food', group: 'Expenses' },
            { value: 'groceries', label: 'Groceries', group: 'Expenses', depth: 1 },
            { value: 'rent', label: 'Rent', group: 'Expenses', hint: 'Monthly' },
            { value: 'salary', label: 'Salary', group: 'Income' },
            { value: 'old', label: 'Old category', group: 'Income', disabled: true },
          ]"
        />
        <KCombobox v-model="treeChoice" label="Category (tree options)" :options="treeOptions" />
        <KCombobox
          v-model="big"
          label="Account (500 options)"
          placeholder="Search accounts"
          :options="bigOptions"
        />
        <KCombobox
          v-model="described"
          label="Description (free text)"
          free-text
          :options="
            suggestions
              .filter(
                (d) =>
                  (described ?? '') !== '' &&
                  d.toLowerCase().startsWith((described ?? '').toLowerCase()),
              )
              .map((d) => ({ value: d, label: d }))
          "
        />
        <KCombobox
          v-model="withCreate"
          label="Category (with create)"
          :options="[
            { value: 'food', label: 'Food' },
            { value: 'hidden', label: 'Old savings', hint: 'Hidden', untilTyped: true },
          ]"
          :create="
            (q: string) => (q === '' ? [] : [{ id: 'new', label: `Create category '${q}'` }])
          "
        />
      </div>
    </section>
    <section class="gallery-component" data-component="KCheckbox">
      <h3>KCheckbox</h3>
      <div class="gallery-row">
        <KCheckbox v-model="checked" label="Checked" />
        <KCheckbox v-model="unchecked" label="Unchecked" />
        <KCheckbox v-model="mixed" label="Some selected" />
      </div>
    </section>
    <section class="gallery-component" data-component="KRadioGroup">
      <h3>KRadioGroup</h3>
      <KRadioGroup
        v-model="theme"
        label="Theme"
        :options="[
          { value: 'system', label: 'System', description: 'Follows your operating system' },
          { value: 'light', label: 'Light' },
          { value: 'dark', label: 'Dark' },
        ]"
      />
    </section>
    <section class="gallery-component" data-component="KSwitch">
      <h3>KSwitch</h3>
      <KSwitch v-model="compact" label="Compact density" />
      <KSwitch
        v-model="expert"
        label="Show accounting details"
        description="Debit and credit columns, splits"
      />
    </section>
    <section class="gallery-component" data-component="KTabs">
      <h3>KTabs</h3>
      <KTabs
        v-model="tab"
        :tabs="[
          { value: 'general', label: 'General' },
          { value: 'appearance', label: 'Appearance' },
        ]"
      >
        <template #general><p>General settings</p></template>
        <template #appearance><p>Appearance settings</p></template>
      </KTabs>
    </section>
  </section>
</template>
