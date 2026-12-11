<script setup lang="ts">
import { ref } from 'vue'
import OCheckbox from '../../components/OCheckbox.vue'
import OCombobox from '../../components/OCombobox.vue'
import ORadioGroup from '../../components/ORadioGroup.vue'
import OSelect from '../../components/OSelect.vue'
import OSwitch from '../../components/OSwitch.vue'
import OTabs from '../../components/OTabs.vue'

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
    <section class="gallery-component" data-component="OSelect">
      <h3>OSelect</h3>
      <OSelect
        v-model="lang"
        label="Language"
        :options="[
          { value: 'system', label: 'System' },
          { value: 'en', label: 'English' },
          { value: 'de', label: 'Deutsch' },
        ]"
      />
    </section>
    <section class="gallery-component" data-component="OCombobox">
      <h3>OCombobox</h3>
      <div class="gallery-row">
        <OCombobox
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
        <OCombobox v-model="treeChoice" label="Category (tree options)" :options="treeOptions" />
        <OCombobox
          v-model="big"
          label="Account (500 options)"
          placeholder="Search accounts"
          :options="bigOptions"
        />
        <OCombobox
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
        <OCombobox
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
    <section class="gallery-component" data-component="OCheckbox">
      <h3>OCheckbox</h3>
      <div class="gallery-row">
        <OCheckbox v-model="checked" label="Checked" />
        <OCheckbox v-model="unchecked" label="Unchecked" />
        <OCheckbox v-model="mixed" label="Some selected" />
      </div>
    </section>
    <section class="gallery-component" data-component="ORadioGroup">
      <h3>ORadioGroup</h3>
      <ORadioGroup
        v-model="theme"
        label="Theme"
        :options="[
          { value: 'system', label: 'System', description: 'Follows your operating system' },
          { value: 'light', label: 'Light' },
          { value: 'dark', label: 'Dark' },
        ]"
      />
    </section>
    <section class="gallery-component" data-component="OSwitch">
      <h3>OSwitch</h3>
      <OSwitch v-model="compact" label="Compact density" />
      <OSwitch
        v-model="expert"
        label="Show accounting details"
        description="Debit and credit columns, splits"
      />
    </section>
    <section class="gallery-component" data-component="OTabs">
      <h3>OTabs</h3>
      <OTabs
        v-model="tab"
        :tabs="[
          { value: 'general', label: 'General' },
          { value: 'appearance', label: 'Appearance' },
        ]"
      >
        <template #general><p>General settings</p></template>
        <template #appearance><p>Appearance settings</p></template>
      </OTabs>
    </section>
  </section>
</template>
