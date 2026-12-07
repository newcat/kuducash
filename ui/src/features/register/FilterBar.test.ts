import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { useRegisterFilters } from '@/stores/register-filters'
import { testGlobal } from '@/test/global'
import FilterBar from './FilterBar.vue'

function mountBar(category = false) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const g = testGlobal()
  return render(FilterBar, {
    props: { accountId: 'a', category },
    global: { ...g, plugins: [...g.plugins, pinia] },
  })
}

describe('FilterBar', () => {
  beforeEach(() => {
    localStorage.clear()
  })
  afterEach(() => {
    cleanup()
  })

  it('debounces the text by 200 ms before it reaches the store', async () => {
    mountBar()
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search' }), 'rewe')
    expect(useRegisterFilters().get('a').text).toBe('')
    await new Promise((r) => setTimeout(r, 250))
    expect(useRegisterFilters().get('a').text).toBe('rewe')
  })

  it('Status is hidden in a category register', () => {
    mountBar(true)
    expect(screen.queryByRole('combobox', { name: 'Status' })).toBeNull()
    expect(screen.getByRole('combobox', { name: 'Period' })).toBeTruthy()
    cleanup()
    mountBar(false)
    expect(screen.getByRole('combobox', { name: 'Status' })).toBeTruthy()
  })

  it('Custom range shows From and To', async () => {
    mountBar()
    expect(screen.queryByText('From')).toBeNull()
    useRegisterFilters().set('a', { ...useRegisterFilters().get('a'), period: 'custom' })
    await new Promise((r) => setTimeout(r, 0))
    expect(screen.getByText('From')).toBeTruthy()
    expect(screen.getByText('To')).toBeTruthy()
  })

  it('shows what the store holds', () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    useRegisterFilters().set('a', { ...useRegisterFilters().get('a'), text: 'kept' })
    const g = testGlobal()
    render(FilterBar, {
      props: { accountId: 'a', category: false },
      global: { ...g, plugins: [...g.plugins, pinia] },
    })
    expect(screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search' }).value).toBe('kept')
  })
})
