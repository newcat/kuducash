<script setup lang="ts">
import { PanelLeft, Undo2 } from '@lucide/vue'
import KBadge from '../../components/KBadge.vue'
import KButton from '../../components/KButton.vue'
import KIconButton from '../../components/KIconButton.vue'
import KKbd from '../../components/KKbd.vue'
import KLink from '../../components/KLink.vue'

const variants = ['primary', 'secondary', 'ghost', 'danger'] as const
const tones = ['neutral', 'info', 'success', 'warning', 'danger'] as const
</script>

<template>
  <section class="gallery-section" data-section="Actions">
    <h2>Actions</h2>
    <section class="gallery-component" data-component="KButton">
      <h3>KButton</h3>
      <div v-for="v in variants" :key="v" class="gallery-row">
        <div class="gallery-state"><span>default</span><KButton :variant="v">Save</KButton></div>
        <div class="gallery-state">
          <span>hover</span><KButton :variant="v" data-force-state="hover">Save</KButton>
        </div>
        <div class="gallery-state">
          <span>disabled</span><KButton :variant="v" disabled>Save</KButton>
        </div>
        <div class="gallery-state">
          <span>pending</span><KButton :variant="v" pending>Save</KButton>
        </div>
      </div>
    </section>
    <section class="gallery-component" data-component="KIconButton">
      <h3>KIconButton and KTooltip</h3>
      <div class="gallery-row">
        <KIconButton :icon="PanelLeft" label="Toggle sidebar" shortcut="Mod+\" />
        <KIconButton :icon="Undo2" label="Undo" shortcut="Mod+Z" data-force-state="hover" />
      </div>
    </section>
    <section class="gallery-component" data-component="KLink">
      <h3>KLink</h3>
      <div class="gallery-row"><KLink href="#links">Read about starting balances</KLink></div>
    </section>
    <section class="gallery-component" data-component="KKbd">
      <h3>KKbd</h3>
      <div class="gallery-row">
        <KKbd shortcut="Mod+K" />
        <KKbd shortcut="Mod+Shift+L" />
        <KKbd shortcut="G O" />
      </div>
    </section>
    <section class="gallery-component" data-component="KBadge">
      <h3>KBadge</h3>
      <div class="gallery-row">
        <KBadge v-for="t in tones" :key="t" :tone="t">{{ t === 'neutral' ? 'Cleared' : t }}</KBadge>
      </div>
    </section>
  </section>
</template>
