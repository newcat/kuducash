import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { testGlobal } from '@/test/global'
import KBadge from './KBadge.vue'
import KEmptyState from './KEmptyState.vue'
import KFieldError from './KFieldError.vue'
import KInlineMessage from './KInlineMessage.vue'
import KSkeleton from './KSkeleton.vue'

const ICON = {
  info: 'lucide-info',
  success: 'lucide-circle-check',
  warning: 'lucide-triangle-alert',
  danger: 'lucide-circle-alert',
} as const

describe('feedback', () => {
  it('UX-PRINCIPLES-AC8: every tone of KInlineMessage, KBadge and KFieldError carries an icon or text', () => {
    for (const tone of ['info', 'success', 'warning', 'danger'] as const) {
      const m = mount(KInlineMessage, {
        props: { tone },
        slots: { default: 'Saved.' },
        global: testGlobal(),
      })
      expect(m.get('svg').classes().join(' '), tone).toContain(ICON[tone])
      expect(m.text()).toContain('Saved.')
    }
    for (const tone of ['neutral', 'info', 'success', 'warning', 'danger'] as const) {
      const b = mount(KBadge, {
        props: { tone },
        slots: { default: 'Cleared' },
        global: testGlobal(),
      })
      expect(b.text(), tone).toBe('Cleared')
    }
    const e = mount(KFieldError, { slots: { default: 'Enter a name.' }, global: testGlobal() })
    expect(e.get('svg').classes().join(' ')).toContain(ICON.danger)
    expect(e.get('[aria-live="polite"]').text()).toBe('Enter a name.')
  })

  it('KInlineMessage shows details behind a disclosure and an action', () => {
    const m = mount(KInlineMessage, {
      props: { tone: 'danger', details: 'Code: storage.io' },
      slots: { default: 'Could not save.', action: '<button>Retry</button>' },
      global: testGlobal(),
    })
    expect(m.get('details summary').text()).toBe('Details')
    expect(m.get('details').text()).toContain('Code: storage.io')
    expect(m.find('button').text()).toBe('Retry')
  })

  it('KInlineMessage can be dismissed', async () => {
    const m = mount(KInlineMessage, {
      props: { tone: 'info', dismissible: true },
      slots: { default: 'Hi' },
      global: testGlobal(),
    })
    await m.get('button').trigger('click')
    expect(m.emitted('dismiss')).toHaveLength(1)
  })

  it('UX-PRINCIPLES-AC11: KEmptyState warns in development without an action', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined)
    mount(KEmptyState, {
      props: { title: 'No accounts yet', text: 'Add one.' },
      global: testGlobal(),
    })
    expect(warn).toHaveBeenCalled()
    warn.mockClear()
    const w = mount(KEmptyState, {
      props: { title: 'No accounts yet', text: 'Add one.' },
      slots: { actions: '<button>Add account</button>' },
      global: testGlobal(),
    })
    expect(warn).not.toHaveBeenCalled()
    expect(w.get('h2').text()).toBe('No accounts yet')
    warn.mockRestore()
  })

  it('KSkeleton renders placeholder rows hidden from assistive technology', () => {
    const w = mount(KSkeleton, { props: { rows: 3 }, global: testGlobal() })
    expect(w.findAll('.k-skeleton__row')).toHaveLength(3)
    expect(w.attributes('aria-hidden')).toBe('true')
  })
})
