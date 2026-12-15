import { CircleAlert, PanelLeft } from '@lucide/vue'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { testGlobal } from '@/test/global'
import KButton from './KButton.vue'
import KIcon from './KIcon.vue'
import KIconButton from './KIconButton.vue'
import KKbd from './KKbd.vue'

afterEach(() => {
  document.body.replaceChildren()
})

describe('actions', () => {
  it('UX-DESIGN-SYSTEM-AC12: KIconButton has its label as accessible name and shows label + shortcut on focus', async () => {
    const w = mount(KIconButton, {
      props: { label: 'Toggle sidebar', icon: PanelLeft, shortcut: 'Mod+\\' },
      attachTo: document.body,
      global: testGlobal(),
    })
    expect(w.get('button').attributes('aria-label')).toBe('Toggle sidebar')
    await w.get('button').trigger('focus')
    await flushPromises()
    const tip = document.body.querySelector('[role="tooltip"]')
    expect(tip?.textContent).toContain('Toggle sidebar')
    expect(document.body.querySelector('kbd')?.textContent).toContain('Ctrl')
    w.unmount()
  })

  it('KKbd uses ⌘ on macOS and Ctrl elsewhere, and spells sequences', () => {
    const mac = mount(KKbd, {
      props: { shortcut: 'Mod+Shift+L' },
      global: testGlobal({ platform: { isMac: true } }),
    })
    expect(mac.text()).toBe('⌘⇧L')
    const pc = mount(KKbd, { props: { shortcut: 'Mod+Shift+L' }, global: testGlobal() })
    expect(pc.text()).toBe('Ctrl+Shift+L')
    const seq = mount(KKbd, { props: { shortcut: 'G O' }, global: testGlobal() })
    expect(seq.text()).toBe('G then O')
  })

  it('KButton keeps its width while pending', async () => {
    const w = mount(KButton, {
      props: { pending: false },
      slots: { default: 'Save' },
      global: testGlobal(),
    })
    expect(w.get('button').attributes('style') ?? '').not.toContain('min-width')
    await w.setProps({ pending: true })
    expect(w.get('button').attributes('style')).toContain('min-width')
    expect(w.get('button').attributes('aria-busy')).toBe('true')
    await w.setProps({ pending: false })
    expect(w.get('button').attributes('style') ?? '').not.toContain('min-width')
  })

  it('KButton defaults to type=button and its variant', () => {
    const w = mount(KButton, {
      props: { variant: 'danger' },
      slots: { default: 'Delete' },
      global: testGlobal(),
    })
    expect(w.get('button').attributes('type')).toBe('button')
    expect(w.get('button').classes()).toContain('k-button--danger')
  })

  it('KIcon is hidden from assistive technology without a label', () => {
    const hidden = mount(KIcon, { props: { icon: CircleAlert } })
    expect(hidden.get('svg').attributes('aria-hidden')).toBe('true')
    const named = mount(KIcon, { props: { icon: CircleAlert, label: 'Error' } })
    expect(named.get('svg').attributes('aria-label')).toBe('Error')
    expect(named.get('svg').attributes('role')).toBe('img')
  })
})
