<script setup lang="ts">
import { ref } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import OAmountInput from '../../components/OAmountInput.vue'
import ODateInput from '../../components/ODateInput.vue'
import OField from '../../components/OField.vue'
import OFieldError from '../../components/OFieldError.vue'
import OTextInput from '../../components/OTextInput.vue'

const eur: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }
const usd: CommodityView = { kind: 'currency', code: 'USD', scale: 2 }
const name = ref('Checking')
const empty = ref('')
const search = ref('')
const note = ref('Weekly shop\nPaid by card')
const amount = ref<string | null>('1234.50')
const other = ref<string | null>(null)
const price = ref<string | null>('98.41')
const date = ref<string | null>('2026-11-28')
</script>

<template>
  <section class="gallery-section" data-section="Fields">
    <h2>Fields</h2>
    <section class="gallery-component" data-component="OField">
      <h3>OField and OTextInput</h3>
      <div class="gallery-row">
        <OField label="Name" hint="As on your statement"><OTextInput v-model="name" /></OField>
        <OField label="Name" error="Enter a name."><OTextInput v-model="empty" /></OField>
        <OField label="Search"
          ><OTextInput v-model="search" type="search" placeholder="Payee or memo"
        /></OField>
        <OField label="Note"><OTextInput v-model="note" multiline /></OField>
      </div>
    </section>
    <section class="gallery-component" data-component="OAmountInput">
      <h3>OAmountInput</h3>
      <div class="gallery-row">
        <OField label="Amount"><OAmountInput v-model="amount" :commodity="eur" /></OField>
        <OField label="Amount in USD"><OAmountInput v-model="other" :commodity="usd" /></OField>
        <OField label="Price in EUR"
          ><OAmountInput v-model="price" :commodity="eur" price
        /></OField>
      </div>
    </section>
    <section class="gallery-component" data-component="ODateInput">
      <h3>ODateInput</h3>
      <div class="gallery-row">
        <OField label="Date"><ODateInput v-model="date" label="Date" /></OField>
      </div>
    </section>
    <section class="gallery-component" data-component="OFieldError">
      <h3>OFieldError</h3>
      <OFieldError>That doesn't look like an amount.</OFieldError>
    </section>
  </section>
</template>
