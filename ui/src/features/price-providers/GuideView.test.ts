import { readFileSync } from 'node:fs'
import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { openBookHandlers } from '@/test/book'
import { settle } from '@/test/dom'
import { expectNoAxeViolations } from '@/test/axe'
import { mountComponent } from '@/test/mount'
import { resetToasts, useToast } from '@/design-system/components/toast'
import GuideView from './GuideView.vue'

afterEach(() => {
  cleanup()
  resetToasts()
})

const PATH = '/settings/price-providers/guide'
const SOURCE = readFileSync('../docs/price-providers.md', 'utf8')

describe('Guide view', () => {
  it('FEAT-PRICE-PROVIDERS-AC20: copy all copies the exact source', async () => {
    const copyText = vi.fn((_text: string) => Promise.resolve())
    await mountComponent(GuideView, { path: PATH, platform: { copyText } })
    await userEvent.click(screen.getByRole('button', { name: 'Copy all' }))
    await settle()
    expect(copyText).toHaveBeenCalledTimes(1)
    expect(copyText.mock.calls[0]?.[0]).toBe(SOURCE)
    expect(useToast().toasts.value.at(-1)?.text).toBe('Guide copied.')
  })

  it('FEAT-PRICE-PROVIDERS-AC20: a failed copy says so', async () => {
    const copyText = vi.fn((_text: string) => Promise.reject(new Error('denied')))
    await mountComponent(GuideView, { path: PATH, platform: { copyText } })
    await userEvent.click(screen.getByRole('button', { name: 'Copy all' }))
    await settle()
    expect(useToast().toasts.value.at(-1)?.text).toBe("Couldn't copy the guide.")
  })

  it('FEAT-PRICE-PROVIDERS-AC20: the guide shows its first heading, works offline and has no violations', async () => {
    const calls: string[] = []
    const base = openBookHandlers()
    const handlers = Object.fromEntries(
      Object.entries(base).map(([name, h]) => [
        name,
        (...args: unknown[]) => {
          calls.push(name)
          return (h as (...a: unknown[]) => unknown)(...args)
        },
      ]),
    )
    const { container } = await mountComponent(GuideView, { path: PATH, handlers })
    await settle()
    const heading = screen.getByRole('heading', { name: 'Writing a price provider' })
    expect(heading.tagName).toBe('H2')
    expect(screen.getAllByRole('heading', { level: 1 })).toHaveLength(1)
    expect(container.querySelector('#prices-in-another-currency')).toBeTruthy()
    expect(calls).toEqual([])
    await expectNoAxeViolations(container)
  })

  it('FEAT-PRICE-PROVIDERS-AC23: the parent above the title leads back to the list', async () => {
    await mountComponent(GuideView, { path: PATH, handlers: openBookHandlers() })
    expect(screen.getByRole('link', { name: 'Price providers' }).getAttribute('href')).toBe(
      '/settings/price-providers',
    )
  })
})
