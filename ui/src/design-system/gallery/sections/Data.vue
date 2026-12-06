<script setup lang="ts">
import { h } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import OAmount from '../../components/OAmount.vue'
import ODate from '../../components/ODate.vue'
import OTable from '../../components/OTable.vue'
import type { OColumn } from '../../components/table'

interface Row {
  id: string
  date: string
  payee: string
  amount: string
}
const eur: CommodityView = { kind: 'currency', code: 'EUR', scale: 2 }
const usd: CommodityView = { kind: 'currency', code: 'USD', scale: 2 }
const vwce: CommodityView = { kind: 'security', symbol: 'VWCE', namespace: 'FUND', scale: 3 }
const rows: Row[] = Array.from({ length: 1000 }, (_, i) => ({
  id: `t${String(i)}`,
  date: `2026-${String((i % 12) + 1).padStart(2, '0')}-${String((i % 28) + 1).padStart(2, '0')}`,
  payee: i % 2 === 0 ? 'Bakery' : 'Salary',
  amount: i % 2 === 0 ? `-${String(i % 90)}.50` : `${String(1000 + i)}.00`,
}))
const columns: OColumn<Row>[] = [
  { id: 'date', header: 'Date', cell: (r) => h(ODate, { value: r.date }) },
  { id: 'payee', header: 'Payee', cell: (r) => r.payee },
  {
    id: 'amount',
    header: 'Amount',
    numeric: true,
    cell: (r) => h(OAmount, { value: r.amount, commodity: eur, role: 'flow' }),
  },
]
</script>

<template>
  <section class="gallery-section" data-section="Data">
    <h2>Data</h2>
    <section class="gallery-component" data-component="OAmount">
      <h3>OAmount</h3>
      <div class="gallery-row">
        <OAmount value="1250.00" :commodity="eur" role="flow" />
        <OAmount value="-42.50" :commodity="eur" role="flow" />
        <OAmount value="0.00" :commodity="eur" role="flow" />
        <OAmount value="-120.00" :commodity="eur" role="balance" />
        <OAmount value="1250.00" :commodity="usd" role="balance" />
        <OAmount value="12.375" :commodity="vwce" role="balance" />
        <OAmount value="48210.00" :commodity="eur" role="headline" class="data__headline" />
      </div>
    </section>
    <section class="gallery-component" data-component="ODate">
      <h3>ODate</h3>
      <div class="gallery-row">
        <ODate value="2026-11-28" />
        <ODate value="2026-11-28" date-style="medium" />
        <ODate value="2026-11-28" date-style="long" />
      </div>
    </section>
    <section class="gallery-component" data-component="OTable">
      <h3>OTable</h3>
      <div class="data__table">
        <OTable
          :rows="rows"
          :columns="columns"
          :row-key="(r: Row) => r.id"
          label="Transactions"
          selected="t2"
        />
      </div>
    </section>
  </section>
</template>

<style scoped>
.data__headline {
  font-size: var(--o-text-display);
  line-height: var(--o-text-display-lh);
  font-weight: var(--o-weight-semibold);
}
.data__table {
  block-size: calc(var(--o-row-height) * 8);
}
</style>
