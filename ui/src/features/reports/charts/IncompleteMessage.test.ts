import { cleanup, render, screen } from '@testing-library/vue'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import { createRouter, createMemoryHistory } from 'vue-router'
import IncompleteMessage from './IncompleteMessage.vue'

describe('IncompleteMessage', () => {
  afterEach(cleanup)

  it('FEAT-REPORTS-BASIC-AC2: names VWCE (Jan–Mar 2026) and links to /prices?focus=<id>', async () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/:p(.*)*', component: { template: '<div />' } }],
    })
    await router.push('/')
    const buckets = ['01', '02', '03'].map((m) => ({
      first: `2026-${m}-01`,
      last: `2026-${m}-28`,
      so_far: false,
      whole: true,
    }))
    render(IncompleteMessage, {
      props: {
        missing: [
          { commodity: 'vwce-id', code: 'VWCE', ranges: [{ first_bucket: 0, last_bucket: 2 }] },
        ],
        buckets,
        kind: 'month',
      },
      global: { plugins: [createPinia(), createKuduCashI18n('en'), router] },
    })
    expect(
      screen.getByText(
        'Some values are incomplete because prices are missing: VWCE (Jan–Mar 2026).',
      ),
    ).toBeTruthy()
    const link = screen.getByRole('link', { name: 'Add a price' })
    expect(link.getAttribute('href')).toBe('/prices?focus=vwce-id')
  })
})
