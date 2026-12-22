<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import KButton from '@/design-system/components/KButton.vue'
import { useToast } from '@/design-system/components/toast'
import { usePlatform } from '@/platform/platform'
import ViewHeader from '@/shell/ViewHeader.vue'
import guide from '../../../../docs/price-providers.md?guide'

/**
 * The provider guide (FEAT-PRICE-PROVIDERS 2.1, AC20): docs/price-providers.md built into the
 * app at build time, so it reads offline. Copy all puts the Markdown source on the clipboard,
 * for pasting into an AI assistant. The HTML comes from our own file with raw HTML escaped.
 */
const { t } = useI18n()
const platform = usePlatform()
const toast = useToast()

async function copyAll(): Promise<void> {
  try {
    await platform.copyText(guide.source)
    toast.show({ text: t('price_providers.guide_page.copied') })
  } catch {
    toast.show({ text: t('price_providers.guide_page.copy_failed'), tone: 'danger' })
  }
}

/** `#anchor` links in the guide scroll in place; a hash change would leave the app's route. */
function onClick(event: MouseEvent): void {
  const link = (event.target as Element | null)?.closest('a')
  const href = link?.getAttribute('href') ?? ''
  if (!href.startsWith('#')) return
  event.preventDefault()
  const target = document.getElementById(decodeURIComponent(href.slice(1)))
  target?.scrollIntoView()
}
</script>

<template>
  <section class="guide">
    <ViewHeader
      :title="t('price_providers.guide')"
      :parent-path="t('price_providers.title')"
      parent-to="/settings/price-providers"
    >
      <template #primary>
        <KButton @click="copyAll">{{ t('price_providers.guide_page.copy_all') }}</KButton>
      </template>
    </ViewHeader>
    <!-- eslint-disable-next-line vue/no-v-html -- our own file, built with raw HTML escaped -->
    <article class="guide__body" @click="onClick" v-html="guide.html" />
  </section>
</template>

<style scoped>
/* Prose keeps a readable line length; code may use more, so it need not scroll sideways. */
.guide__body {
  max-inline-size: calc(var(--k-space-9) * 14);
}
.guide__body :deep(:is(h1, h2, h3, p, ul, ol)) {
  max-inline-size: var(--k-measure);
}
.guide__body :deep(h2),
.guide__body :deep(h3) {
  scroll-margin-block-start: var(--k-space-4);
  margin-block: var(--k-space-6) var(--k-space-2);
}
.guide__body :deep(p),
.guide__body :deep(ul),
.guide__body :deep(ol) {
  margin-block: 0 var(--k-space-3);
}
.guide__body :deep(pre) {
  overflow-x: auto;
  padding: var(--k-space-3);
  background: var(--k-color-surface);
  border-radius: var(--k-radius-md);
}
.guide__body :deep(code) {
  font-family: var(--k-font-mono);
}
</style>
