<script setup lang="ts">
import { ref } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import KAmountInput from '../../components/KAmountInput.vue'
import KDateInput from '../../components/KDateInput.vue'
import KField from '../../components/KField.vue'
import KFieldError from '../../components/KFieldError.vue'
import KTextarea from '../../components/KTextarea.vue'
import KTextInput from '../../components/KTextInput.vue'

const hosts = ref('api.mybank.example\ncdn.mybank.example')
const source = ref('function fetch(commodity, request)\n  error("The bank answered 401")\nend\n')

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
    <section class="gallery-component" data-component="KField">
      <h3>KField and KTextInput</h3>
      <div class="gallery-row">
        <KField label="Name" hint="As on your statement"><KTextInput v-model="name" /></KField>
        <KField label="Name" error="Enter a name."><KTextInput v-model="empty" /></KField>
        <KField label="Search"
          ><KTextInput v-model="search" type="search" placeholder="Payee or memo"
        /></KField>
        <KField label="Note"><KTextInput v-model="note" multiline /></KField>
      </div>
    </section>
    <section class="gallery-component" data-component="KTextarea">
      <h3>KTextarea</h3>
      <div class="gallery-row">
        <KField label="Allowed hosts" hint="One host per line"
          ><KTextarea v-model="hosts" :rows="3" label="Allowed hosts"
        /></KField>
        <KField label="Script"
          ><KTextarea v-model="source" variant="code" :rows="5" :highlight-line="2" label="Script"
        /></KField>
      </div>
    </section>
    <section class="gallery-component" data-component="KAmountInput">
      <h3>KAmountInput</h3>
      <div class="gallery-row">
        <KField label="Amount"><KAmountInput v-model="amount" :commodity="eur" /></KField>
        <KField label="Amount in USD"><KAmountInput v-model="other" :commodity="usd" /></KField>
        <KField label="Price in EUR"
          ><KAmountInput v-model="price" :commodity="eur" price
        /></KField>
      </div>
    </section>
    <section class="gallery-component" data-component="KDateInput">
      <h3>KDateInput</h3>
      <div class="gallery-row">
        <KField label="Date"><KDateInput v-model="date" label="Date" /></KField>
      </div>
    </section>
    <section class="gallery-component" data-component="KFieldError">
      <h3>KFieldError</h3>
      <KFieldError>That doesn't look like an amount.</KFieldError>
    </section>
  </section>
</template>
