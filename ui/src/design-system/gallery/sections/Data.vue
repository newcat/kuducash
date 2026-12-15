<script setup lang="ts">
import { h } from 'vue'
import type { CommodityView } from '@/i18n/format/commodity'
import KAmount from '../../components/KAmount.vue'
import KDate from '../../components/KDate.vue'
import KTable from '../../components/KTable.vue'
import type { KColumn } from '../../components/table'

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
const columns: KColumn<Row>[] = [
  { id: 'date', header: 'Date', cell: (r) => h(KDate, { value: r.date }) },
  { id: 'payee', header: 'Payee', cell: (r) => r.payee },
  {
    id: 'amount',
    header: 'Amount',
    numeric: true,
    cell: (r) => h(KAmount, { value: r.amount, commodity: eur, role: 'flow' }),
  },
]
</script>

<template>
  <section class="gallery-section" data-section="Data">
    <h2>Data</h2>
    <section class="gallery-component" data-component="KAmount">
      <h3>KAmount</h3>
      <div class="gallery-row">
        <KAmount value="1250.00" :commodity="eur" role="flow" />
        <KAmount value="-42.50" :commodity="eur" role="flow" />
        <KAmount value="0.00" :commodity="eur" role="flow" />
        <KAmount value="-120.00" :commodity="eur" role="balance" />
        <KAmount value="1250.00" :commodity="usd" role="balance" />
        <KAmount value="12.375" :commodity="vwce" role="balance" />
        <KAmount value="48210.00" :commodity="eur" role="headline" class="data__headline" />
      </div>
    </section>
    <section class="gallery-component" data-component="KDate">
      <h3>KDate</h3>
      <div class="gallery-row">
        <KDate value="2026-11-28" />
        <KDate value="2026-11-28" date-style="medium" />
        <KDate value="2026-11-28" date-style="long" />
      </div>
    </section>
    <section class="gallery-component" data-component="KTable">
      <h3>KTable</h3>
      <div class="data__table">
        <KTable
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
  font-size: var(--k-text-display);
  line-height: var(--k-text-display-lh);
  font-weight: var(--k-weight-semibold);
}
.data__table {
  block-size: calc(var(--k-row-height) * 8);
}
</style>
