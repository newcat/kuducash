<script setup lang="ts">
import { provide, ref, watchEffect } from 'vue'
import { clientKey } from '@/api'
import { createMockClient } from '@/api/mock'
import { formatKey, type FormatContext } from '@/i18n/context'
import KSelect from '../components/KSelect.vue'
import KToastHost from '../components/KToastHost.vue'
import Actions from './sections/Actions.vue'
import Data from './sections/Data.vue'
import Feedback from './sections/Feedback.vue'
import Fields from './sections/Fields.vue'
import Overlays from './sections/Overlays.vue'
import Selection from './sections/Selection.vue'
import Shell from './sections/Shell.vue'
import Tokens from './sections/Tokens.vue'

/** The development-only component gallery (UX-DESIGN-SYSTEM §12). Not translated. */
provide(clientKey, createMockClient({}))
provide(
  formatKey,
  ref<FormatContext>({
    language: 'en',
    formats: 'en-US',
    dateFormat: 'region',
    firstDay: 'region',
    defaultCurrency: 'EUR',
  }),
)

const theme = ref<'light' | 'dark'>(
  document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light',
)
const density = ref<'comfortable' | 'compact'>(
  document.documentElement.dataset.density === 'compact' ? 'compact' : 'comfortable',
)
watchEffect(() => {
  document.documentElement.dataset.theme = theme.value
  document.documentElement.dataset.density = density.value
})
</script>

<template>
  <main class="gallery" data-gallery-root>
    <header class="gallery__header">
      <h1>Component gallery</h1>
      <div class="gallery__controls">
        <KSelect
          v-model="theme"
          label="Theme"
          :options="[
            { value: 'light', label: 'Light' },
            { value: 'dark', label: 'Dark' },
          ]"
        />
        <KSelect
          v-model="density"
          label="Density"
          :options="[
            { value: 'comfortable', label: 'Comfortable' },
            { value: 'compact', label: 'Compact' },
          ]"
        />
      </div>
    </header>
    <Tokens />
    <Actions />
    <Fields />
    <Selection />
    <Overlays />
    <Feedback />
    <Data />
    <Shell />
    <KToastHost />
  </main>
</template>

<style>
.gallery {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-7);
  min-block-size: 100vh;
  box-sizing: border-box;
  padding: var(--k-space-6);
  background: var(--k-color-canvas);
  color: var(--k-color-text);
}
.gallery h1 {
  margin: 0;
  font-size: var(--k-text-xl);
  line-height: var(--k-text-xl-lh);
}
.gallery__header,
.gallery__controls,
.gallery-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--k-space-4);
}
.gallery__header {
  justify-content: space-between;
}
.gallery-section {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.gallery-section > h2 {
  margin: 0;
  font-size: var(--k-text-lg);
  line-height: var(--k-text-lg-lh);
  border-block-end: 1px solid var(--k-color-border-subtle);
}
.gallery-component {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  padding: var(--k-space-5);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-lg);
  background: var(--k-color-surface);
}
.gallery-component > h3 {
  margin: 0;
  font-size: var(--k-text-md);
  line-height: var(--k-text-md-lh);
  color: var(--k-color-text-muted);
}
.gallery-state {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-2);
  min-inline-size: 0;
  max-inline-size: 100%;
}
.gallery-state > span {
  font-size: var(--k-text-xs);
  color: var(--k-color-text-muted);
}
</style>
