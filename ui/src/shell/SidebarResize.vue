<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { usePrefsStore } from '@/stores/prefs'

/** The sidebar's resize handle (UX-APP-SHELL 3.3): drag, or arrow keys when focused. */
const MIN = 200
const MAX = 400
const STEP = 10
const { t } = useI18n()
const prefs = usePrefsStore()
const clamp = (w: number) => Math.min(MAX, Math.max(MIN, Math.round(w)))

function onKeydown(e: KeyboardEvent) {
  const delta: Record<string, number> = { ArrowLeft: -STEP, ArrowRight: STEP }
  const rtl = getComputedStyle(e.currentTarget as Element).direction === 'rtl'
  if (e.key in delta) {
    e.preventDefault()
    prefs.set(
      'sidebarWidth',
      clamp(prefs.prefs.sidebarWidth + (delta[e.key] ?? 0) * (rtl ? -1 : 1)),
    )
  } else if (e.key === 'Home' || e.key === 'End') {
    e.preventDefault()
    prefs.set('sidebarWidth', e.key === 'Home' ? MIN : MAX)
  }
}
function onPointerDown(e: PointerEvent) {
  const handle = e.currentTarget as HTMLElement
  handle.setPointerCapture(e.pointerId)
  const startX = e.clientX
  const startWidth = prefs.prefs.sidebarWidth
  const rtl = getComputedStyle(handle).direction === 'rtl'
  const move = (m: PointerEvent) => {
    prefs.set('sidebarWidth', clamp(startWidth + (m.clientX - startX) * (rtl ? -1 : 1)))
  }
  const up = () => {
    handle.removeEventListener('pointermove', move)
    handle.removeEventListener('pointerup', up)
  }
  handle.addEventListener('pointermove', move)
  handle.addEventListener('pointerup', up)
}
</script>

<template>
  <div
    class="sidebar-resize"
    role="separator"
    tabindex="0"
    aria-orientation="vertical"
    :aria-label="t('shell.resize')"
    :aria-valuemin="MIN"
    :aria-valuemax="MAX"
    :aria-valuenow="prefs.prefs.sidebarWidth"
    @keydown="onKeydown"
    @pointerdown="onPointerDown"
  />
</template>

<style scoped>
.sidebar-resize {
  position: absolute;
  inset-block: 0;
  inset-inline-end: calc(var(--k-space-1) * -1);
  inline-size: var(--k-space-2);
  cursor: col-resize;
  touch-action: none;
}
.sidebar-resize:hover,
.sidebar-resize:focus-visible {
  background: var(--k-color-accent);
}
.sidebar-resize:focus-visible {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset);
}
</style>
