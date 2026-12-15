<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { MoneyDto, RegisterSummaryDto } from '@/api/generated/types'
import KAmount from '@/design-system/components/KAmount.vue'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import type { CommodityView } from '@/i18n/format/commodity'

/** The summary strip (FEAT-REGISTER 1.3, 8.3): every value comes from the core. */
defineProps<{
  summary: RegisterSummaryDto | undefined
  category: boolean
  commodity: (id: string) => CommodityView
  /** A statement is pending (FEAT-RECONCILE 6.2): the badge with Continue. */
  reconciling?: boolean
}>()
defineEmits<{ continue: [] }>()
const { t } = useI18n()
const key = (m: MoneyDto) => m.commodity
</script>

<template>
  <section v-if="summary" class="register-summary" :aria-label="t('register.summary.label')">
    <dl class="register-summary__values">
      <div class="register-summary__item">
        <dt>{{ t('register.summary.balance') }}</dt>
        <dd>
          <KAmount
            v-for="m in summary.balance"
            :key="key(m)"
            :value="m.amount"
            :commodity="commodity(m.commodity)"
            role="headline"
          />
        </dd>
      </div>
      <div v-if="!category" class="register-summary__item">
        <dt>{{ t('register.summary.cleared') }}</dt>
        <dd>
          <KAmount
            v-for="m in summary.cleared"
            :key="key(m)"
            :value="m.amount"
            :commodity="commodity(m.commodity)"
          />
        </dd>
      </div>
      <div v-if="summary.including_upcoming" class="register-summary__item">
        <dt>{{ t('register.summary.including_upcoming') }}</dt>
        <dd>
          <KAmount
            v-for="m in summary.including_upcoming"
            :key="key(m)"
            :value="m.amount"
            :commodity="commodity(m.commodity)"
          />
        </dd>
      </div>
    </dl>
    <p v-if="reconciling" class="register-summary__reconciling">
      <KBadge tone="info">{{ t('register.summary.reconciling') }}</KBadge>
      <KButton variant="ghost" @click="$emit('continue')">{{
        t('register.summary.continue')
      }}</KButton>
    </p>
    <p v-if="summary.mixed" class="register-summary__note">{{ t('register.summary.mixed') }}</p>
  </section>
</template>

<style scoped>
.register-summary {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
  padding-block: var(--k-space-3);
}
.register-summary__values {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-6);
  margin: 0;
}
.register-summary__item {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-1);
}
.register-summary__item dt {
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.register-summary__item dd {
  display: flex;
  gap: var(--k-space-3);
  margin: 0;
  font-weight: var(--k-weight-semibold);
}
.register-summary__note {
  margin: 0;
  font-size: var(--k-text-sm);
  color: var(--k-color-text-muted);
}
.register-summary__reconciling {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-3);
  margin: 0;
}
</style>
