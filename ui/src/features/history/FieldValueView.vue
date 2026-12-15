<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import KAmount from '@/design-system/components/KAmount.vue'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { fieldText, type FieldValue } from './diff'

/** One field value; amounts use KAmount (FEAT-HISTORY 5.5). */
const { value } = defineProps<{ value: FieldValue }>()
const { t } = useI18n()
const ctx = useFormat()
const money = computed(() =>
  value.kind === 'money' && value.commodity
    ? { value: value.value, commodity: commodityView(value.commodity) }
    : null,
)
const asText = computed(() => fieldText(value, (k, p) => t(k, p ?? {}), ctx.value))
</script>

<template>
  <span v-if="money && value.kind === 'money'" class="field-value">
    <template v-if="value.prefix">{{ `${t(value.prefix)} ` }}</template>
    <KAmount :value="money.value" :commodity="money.commodity" />
    <template v-if="value.suffix">{{ ` ${t(value.suffix)}` }}</template>
  </span>
  <span v-else class="field-value">{{ asText }}</span>
</template>
