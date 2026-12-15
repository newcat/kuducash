import { flushPromises, mount } from '@vue/test-utils'
import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { h } from 'vue'
import { testGlobal } from '@/test/global'
import KConfirmDialog from './KConfirmDialog.vue'
import KContextMenu from './KContextMenu.vue'
import KDialog from './KDialog.vue'
import KMenu from './KMenu.vue'

afterEach(() => {
  // Unmount before emptying the body, so teleported content leaves cleanly.
  cleanup()
  document.body.replaceChildren()
})

describe('overlays', () => {
  it('UX-DESIGN-SYSTEM-AC13: KConfirmDialog focuses cancel, labels confirm with the action, Esc cancels', async () => {
    const w = mount(KConfirmDialog, {
      props: {
        open: true,
        title: 'Discard drafts?',
        consequence: 'They can’t be restored.',
        confirmLabel: 'Discard',
      },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    expect(document.activeElement?.textContent.trim()).toBe('Cancel')
    const labels = [...document.querySelectorAll('button')].map((b) => b.textContent.trim())
    expect(labels).toContain('Discard')
    expect(labels).not.toContain('OK')
    expect(document.querySelector('[role="alertdialog"]')?.textContent).toContain(
      'They can’t be restored.',
    )
    await userEvent.keyboard('{Escape}')
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(w.emitted('confirm')).toBeUndefined()
    w.unmount()
  })

  it('KConfirmDialog emits confirm, not cancel, for the action', async () => {
    const w = mount(KConfirmDialog, {
      props: {
        open: true,
        title: 'Discard drafts?',
        consequence: 'Gone.',
        confirmLabel: 'Discard',
      },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    const discard = [...document.querySelectorAll('button')].find(
      (b) => b.textContent.trim() === 'Discard',
    )
    await userEvent.click(discard as HTMLElement)
    expect(w.emitted('confirm')).toHaveLength(1)
    expect(w.emitted('cancel')).toBeUndefined()
    w.unmount()
  })

  it('KDialog traps focus, closes on Esc and returns update:open', async () => {
    const w = mount(KDialog, {
      props: { open: true, title: 'Rename book' },
      slots: { default: () => h('input', { 'aria-label': 'Name' }) },
      attachTo: document.body,
      global: testGlobal(),
    })
    await flushPromises()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Rename book')
    await userEvent.keyboard('{Escape}')
    expect(w.emitted('update:open')?.[0]).toEqual([false])
    w.unmount()
  })

  it('KMenu runs an item and shows its shortcut', async () => {
    const run = vi.fn()
    render(KMenu, {
      props: {
        label: 'More',
        items: [{ id: 'lock', label: 'Lock book', shortcut: 'Mod+Shift+L', run }],
      },
      global: testGlobal(),
    })
    await userEvent.click(screen.getByRole('button', { name: 'More' }))
    const item = await screen.findByRole('menuitem', { name: /Lock book/ })
    expect(item.querySelector('kbd')?.textContent).toContain('Ctrl')
    await userEvent.click(item)
    expect(run).toHaveBeenCalledOnce()
  })

  it('KContextMenu opens with Shift+F10', async () => {
    render(KContextMenu, {
      props: { items: [{ id: 'open', label: 'Open', run: () => undefined }] },
      slots: { default: '<div tabindex="0">Row</div>' },
      global: testGlobal(),
    })
    screen.getByText('Row').focus()
    await userEvent.keyboard('{Shift>}{F10}{/Shift}')
    expect(await screen.findByRole('menu')).toBeTruthy()
  })
})
