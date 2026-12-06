<script setup lang="ts">
import { SEMANTIC_TOKENS } from '../../tokens/names'

const colours = SEMANTIC_TOKENS.filter((t) => t.startsWith('--o-color-'))
const spaces = SEMANTIC_TOKENS.filter((t) => t.startsWith('--o-space-'))
const texts = SEMANTIC_TOKENS.filter((t) => /^--o-text-[a-z0-9]+$/.test(t) && t !== '--o-text-body')
</script>

<template>
  <section class="gallery-section" data-section="Tokens">
    <h2>Tokens</h2>
    <div class="gallery-component">
      <h3>Colours</h3>
      <ul class="tokens__swatches">
        <li v-for="t in colours" :key="t" class="tokens__swatch">
          <span class="tokens__chip" :style="{ background: `var(${t})` }" />
          <code>{{ t }}</code>
        </li>
      </ul>
    </div>
    <div class="gallery-component">
      <h3>Type</h3>
      <p
        v-for="t in texts"
        :key="t"
        :style="{ fontSize: `var(${t})`, lineHeight: `var(${t}-lh)`, margin: 0 }"
      >
        {{ t }} — €1,234.50
      </p>
    </div>
    <div class="gallery-component">
      <h3>Spacing</h3>
      <div v-for="t in spaces" :key="t" class="gallery-row">
        <code class="tokens__name">{{ t }}</code>
        <span class="tokens__bar" :style="{ inlineSize: `var(${t})` }" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.tokens__swatches {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(calc(var(--o-space-9) * 4), 1fr));
  gap: var(--o-space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}
.tokens__swatch {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
  min-inline-size: 0;
}
.tokens__swatch code {
  overflow-wrap: anywhere;
  font-size: var(--o-text-xs);
}
.tokens__chip {
  flex: none;
  inline-size: var(--o-space-7);
  block-size: var(--o-space-7);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-sm);
}
.tokens__name {
  inline-size: calc(var(--o-space-9) * 2);
  font-size: var(--o-text-xs);
}
.tokens__bar {
  block-size: var(--o-space-3);
  background: var(--o-color-accent);
}
</style>
