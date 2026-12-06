<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePlatform } from '@/platform/platform'

const { shortcut } = defineProps<{ shortcut: string }>()
const { t } = useI18n()
const platform = usePlatform()

const KEYS: Record<string, string> = {
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Escape: 'Esc',
}
const MAC: Record<string, string> = { Mod: '⌘', Shift: '⇧', Alt: '⌥', Ctrl: '⌃' }

/** `Mod+Shift+L` → one chord; `G O` → a sequence of chords (Task 12's format). */
const chords = computed(() =>
  shortcut.split(' ').map((chord) => {
    const parts = chord.endsWith('++') ? [...chord.slice(0, -2).split('+'), '+'] : chord.split('+')
    if (platform.isMac) return parts.map((p) => MAC[p] ?? KEYS[p] ?? p).join('')
    const names: Record<string, string> = {
      Mod: t('ds.kbd.ctrl'),
      Ctrl: t('ds.kbd.ctrl'),
      Shift: t('ds.kbd.shift'),
      Alt: t('ds.kbd.alt'),
    }
    return parts.map((p) => names[p] ?? KEYS[p] ?? p).join('+')
  }),
)
const then = computed(() => ` ${t('ds.kbd.then')} `)
</script>

<template>
  <kbd class="o-kbd" :data-shortcut="shortcut"
    ><template v-for="(chord, i) in chords" :key="i"
      ><template v-if="i > 0">{{ then }}</template
      ><kbd class="o-kbd__key">{{ chord }}</kbd></template
    ></kbd
  >
</template>

<style scoped>
.o-kbd {
  font-family: var(--o-font-sans);
  font-size: var(--o-text-xs);
  line-height: var(--o-text-xs-lh);
  color: var(--o-color-text-muted);
  white-space: nowrap;
}
.o-kbd__key {
  font-family: inherit;
  padding-inline: var(--o-space-2);
  border: 1px solid var(--o-color-border);
  border-radius: var(--o-radius-sm);
  background: var(--o-color-surface-sunken);
}
</style>
