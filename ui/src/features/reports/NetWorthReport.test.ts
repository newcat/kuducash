import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { NetWorthResultDto } from '@/api/generated/types'
import { announcement } from '@/shell/announce'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { agg, netWorthReady, nwPoint, reportHandlers } from './testing'

const PATH = '/reports/net-worth?period=custom&from=2026-11&to=2026-12'

/** AC1's book: Nov 30 and Dec 9 2026. */
const ac1 = (): NetWorthResultDto =>
  netWorthReady(
    [
      nwPoint('2026-11', agg('3000.00'), agg('-500.00'), agg('2500.00')),
      nwPoint('2026-12', agg('3200.00'), agg('-300.00'), agg('2900.00'), true),
    ],
    {
      change: agg('400.00'),
      sheet: [
        { account: 'checking', depth: 0, value: agg('3200.00') },
        { account: 'card', depth: 0, value: agg('-300.00') },
      ],
    },
  )

async function open(result: () => NetWorthResultDto = ac1, path = PATH) {
  const shell = await mountShell({
    path,
    handlers: reportHandlers({ report_net_worth: result }),
  })
  return shell
}
const chart = () => screen.getByRole('group', { name: /^Net worth, / })
const tip = () => document.querySelector('[data-testid="line-tip"]')?.textContent ?? ''

describe('NetWorthReport', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-REPORTS-BASIC-AC1: Nov and Dec points and headline €2,900.00', async () => {
    await open()
    expect(chart().getAttribute('aria-label')).toBe('Net worth, Nov 2026 to Dec 2026')
    const headline = document.querySelector('.net-worth__headline')?.textContent ?? ''
    expect(headline).toContain('€2,900.00')
    expect(headline).toContain('+€400.00 since Nov 2026')
    chart().focus()
    const user = userEvent.setup()
    await user.keyboard('{Home}')
    await settle()
    expect(announcement.value).toContain('Nov 2026: ')
    expect(announcement.value).toContain('What you own: €3,000.00')
    expect(announcement.value).toMatch(/What you owe: .*€500\.00/)
    expect(announcement.value).toContain('Net worth: €2,500.00')
    expect(tip()).toContain('€2,500.00')
    await user.keyboard('{ArrowRight}')
    await settle()
    expect(announcement.value).toContain('Dec 2026 so far: ')
    expect(announcement.value).toContain('What you own: €3,200.00')
    expect(announcement.value).toMatch(/What you owe: .*€300\.00/)
    expect(announcement.value).toContain('Net worth: €2,900.00')
    expect(tip()).toContain('Dec 2026 so far')
  })

  it('FEAT-REPORTS-BASIC-AC2: Jan–Mar points carry the warning icon', async () => {
    const missing = (m: string) =>
      nwPoint(
        m,
        agg('1000.00', 'missing', { unconverted: [{ amount: '10.0000', commodity: 'vwce-id' }] }),
        agg('0.00'),
        agg('1000.00', 'missing', { unconverted: [{ amount: '10.0000', commodity: 'vwce-id' }] }),
      )
    await open(
      () =>
        netWorthReady(
          [
            missing('2026-01'),
            missing('2026-02'),
            missing('2026-03'),
            nwPoint('2026-04', agg('2000.00'), agg('0.00'), agg('2000.00')),
          ],
          {
            missing: [
              {
                commodity: 'vwce-id',
                code: 'VWCE',
                ranges: [{ first_bucket: 0, last_bucket: 2 }],
              },
            ],
          },
        ),
      '/reports/net-worth?period=custom&from=2026-01&to=2026-04',
    )
    const icons = [...document.querySelectorAll('.k-chart__warn')]
    expect(icons.map((i) => i.getAttribute('data-first'))).toEqual([
      '2026-01-01',
      '2026-02-01',
      '2026-03-01',
    ])
    expect(document.body.textContent).toContain('VWCE (Jan–Mar 2026)')
    expect(screen.getByRole('link', { name: 'Add a price' }).getAttribute('href')).toBe(
      '/prices?focus=vwce-id',
    )
  })

  it('FEAT-REPORTS-BASIC-AC13: table shows buckets newest first and the balance sheet on the last day', async () => {
    await open()
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    const [buckets, sheet] = screen.getAllByRole('table')
    expect(
      within(buckets as HTMLElement)
        .getAllByRole('columnheader')
        .map((h) => h.textContent.trim()),
    ).toEqual(['Period', 'What you own', 'What you owe', 'Net worth'])
    const rowHeaders = (t: HTMLElement) =>
      within(t)
        .getAllByRole('rowheader')
        .map((h) => h.textContent.trim())
    expect(rowHeaders(buckets as HTMLElement)).toEqual(['Dec 2026 so far', 'Nov 2026'])
    const dec = within(buckets as HTMLElement).getAllByRole('row')[1] as HTMLElement
    expect(dec.textContent).toContain('€3,200.00')
    expect(dec.textContent).toContain('€2,900.00')
    expect(
      within(sheet as HTMLElement).getAllByText(/^Balance sheet on /)[1]?.textContent,
    ).toContain('Dec 31, 2026')
    expect(rowHeaders(sheet as HTMLElement)).toEqual([
      'What you own',
      'Checking',
      'What you owe',
      'Credit card',
    ])
    const rows = within(sheet as HTMLElement).getAllByRole('row')
    expect(rows.map((r) => r.getAttribute('aria-level'))).toEqual([null, null, '1', '2', '1', '2'])
    // Group totals are the last bucket's values.
    expect(rows[2]?.textContent).toContain('€3,200.00')
    expect(rows[4]?.textContent).toContain('€300.00')
  })

  it('FEAT-REPORTS-BASIC-AC18: series named What you own, What you owe, Net worth, no forbidden term', async () => {
    await open()
    const labels = document.querySelector('.k-line')?.textContent ?? ''
    for (const name of ['What you own', 'What you owe', 'Net worth']) expect(labels).toContain(name)
    expectNoForbiddenTerm(document.body.textContent)
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    expectNoForbiddenTerm(document.body.textContent)
  })

  it('Enter on a point does nothing', async () => {
    const { router } = await open()
    const before = router.currentRoute.value.fullPath
    chart().focus()
    await settle()
    const user = userEvent.setup()
    await user.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.fullPath).toBe(before)
    expect(screen.queryByRole('dialog')).toBeNull()
  })

  it('stale value shows the icon only in tooltip and table, with the price date', async () => {
    await open(() =>
      netWorthReady([
        nwPoint(
          '2026-11',
          agg('3000.00', 'stale', {
            prices_used: [{ id: 'p1', date: '2026-11-20', inverse: false }],
          }),
          agg('-500.00'),
          agg('2500.00'),
        ),
        nwPoint('2026-12', agg('3200.00'), agg('-300.00'), agg('2900.00'), true),
      ]),
    )
    expect(document.querySelectorAll('.k-chart__warn')).toHaveLength(0)
    chart().focus()
    await settle()
    expect(document.querySelectorAll('.k-chart__tip-icon')).toHaveLength(1)
    expect(tip()).toContain('The price is from Nov 20, 2026.')
    expect(tip()).not.toContain('(')
    const user = userEvent.setup()
    await user.click(screen.getByRole('radio', { name: 'Table' }))
    await settle()
    expect(screen.getAllByRole('img', { name: /Nov 20, 2026/ })).toHaveLength(1)
  })

  it('FEAT-REPORTS-BASIC-AC2: headline marks an incomplete change, not a stale value', async () => {
    const stale = agg('1.00', 'stale', {
      prices_used: [{ id: 'p1', date: '2026-11-20', inverse: false }],
    })
    // Both today's net worth (the last point's net) and the change are stale.
    const pts = [nwPoint('2026-12', agg('1.00'), agg('0.00'), stale)]
    await open(() => netWorthReady(pts, { change: stale }))
    expect(document.querySelectorAll('.net-worth__headline .net-worth__marker')).toHaveLength(0)
    cleanup()
    const missing = agg('1.00', 'missing', { unconverted: [{ amount: '10', commodity: 'x' }] })
    await open(() => netWorthReady(pts, { change: missing }))
    const icons = document.querySelectorAll('.net-worth__headline .net-worth__marker')
    expect(icons).toHaveLength(1)
    expect(icons[0]?.previousElementSibling?.className).toContain('net-worth__since')
  })
})
