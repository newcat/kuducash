<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import OButton from '@/design-system/components/OButton.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OPending from '@/design-system/components/OPending.vue'
import { useConnectionStore } from '@/stores/connection'

/** Shell-wide notices below the view header (UX-APP-SHELL 11.2). */
const { t } = useI18n()
const connection = useConnectionStore()
</script>

<template>
  <OInlineMessage v-if="!connection.online" tone="warning" class="banners__connection">
    <span class="banners__row">
      <OPending />
      <span>{{ t('banner.connection_lost') }}</span>
      <OButton variant="ghost" @click="connection.retryNow()">{{ t('banner.try_now') }}</OButton>
    </span>
  </OInlineMessage>
</template>

<style scoped>
.banners__connection {
  margin-inline: var(--o-space-6);
  margin-block-end: var(--o-space-4);
}
.banners__row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-3);
}
</style>
