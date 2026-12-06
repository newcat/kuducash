<script setup lang="ts">
import { PanelLeft, Undo2 } from '@lucide/vue'
import OBadge from '../../components/OBadge.vue'
import OButton from '../../components/OButton.vue'
import OIconButton from '../../components/OIconButton.vue'
import OKbd from '../../components/OKbd.vue'
import OLink from '../../components/OLink.vue'

const variants = ['primary', 'secondary', 'ghost', 'danger'] as const
const tones = ['neutral', 'info', 'success', 'warning', 'danger'] as const
</script>

<template>
  <section class="gallery-section" data-section="Actions">
    <h2>Actions</h2>
    <section class="gallery-component" data-component="OButton">
      <h3>OButton</h3>
      <div v-for="v in variants" :key="v" class="gallery-row">
        <div class="gallery-state"><span>default</span><OButton :variant="v">Save</OButton></div>
        <div class="gallery-state">
          <span>hover</span><OButton :variant="v" data-force-state="hover">Save</OButton>
        </div>
        <div class="gallery-state">
          <span>disabled</span><OButton :variant="v" disabled>Save</OButton>
        </div>
        <div class="gallery-state">
          <span>pending</span><OButton :variant="v" pending>Save</OButton>
        </div>
      </div>
    </section>
    <section class="gallery-component" data-component="OIconButton">
      <h3>OIconButton and OTooltip</h3>
      <div class="gallery-row">
        <OIconButton :icon="PanelLeft" label="Toggle sidebar" shortcut="Mod+\" />
        <OIconButton :icon="Undo2" label="Undo" shortcut="Mod+Z" data-force-state="hover" />
      </div>
    </section>
    <section class="gallery-component" data-component="OLink">
      <h3>OLink</h3>
      <div class="gallery-row"><OLink href="#links">Read about starting balances</OLink></div>
    </section>
    <section class="gallery-component" data-component="OKbd">
      <h3>OKbd</h3>
      <div class="gallery-row">
        <OKbd shortcut="Mod+K" />
        <OKbd shortcut="Mod+Shift+L" />
        <OKbd shortcut="G O" />
      </div>
    </section>
    <section class="gallery-component" data-component="OBadge">
      <h3>OBadge</h3>
      <div class="gallery-row">
        <OBadge v-for="t in tones" :key="t" :tone="t">{{ t === 'neutral' ? 'Cleared' : t }}</OBadge>
      </div>
    </section>
  </section>
</template>
