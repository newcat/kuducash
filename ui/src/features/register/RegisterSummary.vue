<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { MoneyDto, RegisterSummaryDto } from '@/api/generated/types'
import OAmount from '@/design-system/components/OAmount.vue'
import OBadge from '@/design-system/components/OBadge.vue'
import OButton from '@/design-system/components/OButton.vue'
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
          <OAmount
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
          <OAmount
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
          <OAmount
            v-for="m in summary.including_upcoming"
            :key="key(m)"
            :value="m.amount"
            :commodity="commodity(m.commodity)"
          />
        </dd>
      </div>
    </dl>
    <p v-if="reconciling" class="register-summary__reconciling">
      <OBadge tone="info">{{ t('register.summary.reconciling') }}</OBadge>
      <OButton variant="ghost" @click="$emit('continue')">{{
        t('register.summary.continue')
      }}</OButton>
    </p>
    <p v-if="summary.mixed" class="register-summary__note">{{ t('register.summary.mixed') }}</p>
  </section>
</template>

<style scoped>
.register-summary {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
  padding-block: var(--o-space-3);
}
.register-summary__values {
  display: flex;
  flex-wrap: wrap;
  gap: var(--o-space-6);
  margin: 0;
}
.register-summary__item {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-1);
}
.register-summary__item dt {
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.register-summary__item dd {
  display: flex;
  gap: var(--o-space-3);
  margin: 0;
  font-weight: var(--o-weight-semibold);
}
.register-summary__note {
  margin: 0;
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.register-summary__reconciling {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-3);
  margin: 0;
}
</style>
