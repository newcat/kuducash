import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

function activeLabel(tree: HTMLElement): string {
  const id = tree.getAttribute('aria-activedescendant') ?? ''
  return document.getElementById(id)?.querySelector('.account-tree__name')?.textContent ?? ''
}

describe('AppShell', () => {
  let restoreLayout: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restoreLayout = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restoreLayout()
  })

  it('UX-APP-SHELL-AC5: arrow keys, Home, End, letter and Enter in the tree', async () => {
    const { router } = await mountShell({ path: '/overview' })
    const user = userEvent.setup()
    const tree = screen.getByRole('tree')
    tree.focus()
    expect(activeLabel(tree)).toBe('Accounts')
    await user.keyboard('{ArrowDown}')
    expect(activeLabel(tree)).toBe('Ärzte')
    await user.keyboard('{Home}c')
    expect(activeLabel(tree)).toBe('Cash')
    await user.keyboard('c')
    expect(activeLabel(tree)).toBe('Checking')
    await user.keyboard('f')
    expect(activeLabel(tree)).toBe('Food')
    const food = () => document.getElementById(tree.getAttribute('aria-activedescendant') ?? '')
    expect(food()?.getAttribute('aria-expanded')).toBe('false')
    await user.keyboard('{ArrowRight}')
    expect(food()?.getAttribute('aria-expanded')).toBe('true')
    await user.keyboard('{ArrowRight}')
    expect(activeLabel(tree)).toBe('Groceries')
    await user.keyboard('{ArrowLeft}')
    expect(activeLabel(tree)).toBe('Food')
    await user.keyboard('{ArrowLeft}')
    expect(food()?.getAttribute('aria-expanded')).toBe('false')
    await user.keyboard('{End}')
    expect(activeLabel(tree)).toBe('Adjustments')
    await user.keyboard('{Home}cc{Enter}')
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking')
  })

  it('UX-APP-SHELL-AC1: desktop start screen shows the actions and the empty state', async () => {
    await mountShell({ mode: 'desktop', handlers: { book_overview: failWith('session.missing') } })
    expect(screen.getByText('No books yet.')).toBeTruthy()
    expect(screen.getByText('Create one to get started, or import your GnuCash book.')).toBeTruthy()
    const create = screen.getByRole('button', { name: 'Create a book' })
    expect(create.classList).toContain('k-button--primary')
    expect(screen.getByRole('button', { name: 'Open a book…' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Import from GnuCash…' })).toBeTruthy()
  })

  it('web start screen lists books and marks unencrypted ones as unavailable', async () => {
    const { router } = await mountShell({
      handlers: {
        book_overview: failWith('session.missing'),
        list_books: () => ({
          books: [
            { file_name: 'Plain.kuducash', status: 'unencrypted' },
            { file_name: 'Household.kuducash', status: 'unlockable' },
          ],
        }),
      },
    })
    const options = within(screen.getByRole('listbox')).getAllByRole('option')
    expect(options.map((o) => o.querySelector('.start__file')?.textContent)).toEqual([
      'Household.kuducash',
      'Plain.kuducash',
    ])
    expect(options[1]?.getAttribute('aria-disabled')).toBe('true')
    expect(options[1]?.textContent).toContain("This book isn't encrypted.")
    expect(screen.queryByRole('button', { name: 'Open a book…' })).toBeNull()
    screen.getByRole('listbox').focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/unlock?file=Household.kuducash')
  })

  it('UX-APP-SHELL-AC17: after navigation focus is on h1 and the title is announced', async () => {
    const { router } = await mountShell({ path: '/overview' })
    await router.push('/settings')
    await settle()
    expect(document.activeElement?.tagName).toBe('H1')
    expect(document.activeElement?.textContent).toBe('Settings')
    expect(document.querySelector('[aria-live="polite"].k-visually-hidden')?.textContent).toBe(
      'Settings',
    )
    expect(document.title).toBe('Settings · Household — KuduCash')
  })

  it('UX-APP-SHELL-AC8: a deleted account route shows not found with a link to Overview', async () => {
    await mountShell({ path: '/accounts/deleted-id' })
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Not found')
    expect(screen.getByRole('link', { name: 'Go to Overview' }).getAttribute('href')).toBe(
      '/overview',
    )
  })

  it('UX-APP-SHELL-AC3: the plain sidebar shows Accounts and Categories without equity, and the navigation', async () => {
    await mountShell({ path: '/overview' })
    const nav = screen.getByRole('navigation', { name: 'Sidebar' })
    const tree = within(nav).getByRole('tree')
    for (const group of ['Accounts', 'Categories'])
      expect(within(tree).getByRole('treeitem', { name: new RegExp(`^${group}`) })).toBeTruthy()
    expect(within(tree).queryByRole('treeitem', { name: /Opening balances/ })).toBeNull()
    expect(within(nav).getByRole('link', { name: 'Overview' })).toBeTruthy()
    expect(within(nav).getByRole('link', { name: 'Reports' })).toBeTruthy()
    expect(within(nav).getByRole('button', { name: 'Import' })).toBeTruthy()
    expect(within(nav).getByRole('link', { name: 'Settings' })).toBeTruthy()
  })

  it('FEAT-IMPORT-BANK-AC35: the sidebar Import asks for the target account', async () => {
    const { router } = await mountShell({ path: '/overview' })
    const nav = screen.getByRole('navigation', { name: 'Sidebar' })
    const button = within(nav).getByRole('button', { name: 'Import' })
    expect(button.getAttribute('aria-disabled')).toBeNull()
    await userEvent.click(button)
    await settle()
    expect(screen.getByRole('dialog', { name: 'Import a statement' })).toBeTruthy()
    expect(router.currentRoute.value.path).toBe('/overview')
  })

  it('UX-APP-SHELL-AC7: in web mode a deep link without a session goes to unlock with next', async () => {
    const { router } = await mountShell({
      path: '/accounts/checking',
      handlers: { book_overview: failWith('session.missing') },
    })
    expect(router.currentRoute.value.fullPath).toBe('/unlock?next=/accounts/checking')
  })

  it('UX-APP-SHELL-AC18: at 768 px the sidebar is a drawer; Esc closes it and returns focus to its toggle', async () => {
    const width = window.innerWidth
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 768 })
    try {
      await mountShell({ path: '/overview' })
      expect(screen.queryByRole('navigation', { name: 'Sidebar' })).toBeNull()
      const toggle = screen.getByRole('button', { name: 'Toggle sidebar' })
      await userEvent.click(toggle)
      await settle()
      const drawer = screen.getByRole('dialog')
      expect(within(drawer).getByRole('navigation', { name: 'Sidebar' })).toBeTruthy()
      await userEvent.keyboard('{Escape}')
      await settle()
      expect(screen.queryByRole('navigation', { name: 'Sidebar' })).toBeNull()
      expect(document.activeElement).toBe(toggle)
    } finally {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
    }
  })

  it('FEAT-IMPORT-BANK-AC1: the import route shows the import view of the account', async () => {
    await mountShell({ path: '/accounts/checking/import' })
    await settle()
    expect(screen.getByRole('heading', { level: 1 }).textContent).toContain('Import statement')
    expect(document.title).toContain('Import statement')
  })

  it('drop_statement_starts_import: a dropped statement opens the import view of the register account', async () => {
    let drop: (paths: string[]) => void = () => undefined
    const { router } = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking',
      handlers: openBookHandlers({
        import_source_from_path: failWith('import.not_a_gnucash_book'),
        statement_source_from_path: () => ({ source: 's1', file_name: 'k.xml', format: 'camt053' }),
      }),
      platform: {
        onFileDrop: (h) => {
          drop = h
          return () => undefined
        },
      },
    })
    await settle()
    drop(['/home/k.xml'])
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/import?source=s1')
  })

  it('drop_csv_starts_statement_import: a CSV file is no GnuCash book, so the statement import takes it', async () => {
    let drop: (paths: string[]) => void = () => undefined
    const { router, client } = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking',
      handlers: openBookHandlers({
        import_source_from_path: failWith('import.not_a_gnucash_book'),
        statement_source_from_path: () => ({ source: 's2', file_name: 'k.csv', format: 'csv' }),
      }),
      platform: {
        onFileDrop: (h) => {
          drop = h
          return () => undefined
        },
      },
    })
    await settle()
    drop(['/home/k.csv'])
    await settle()
    expect(client.calls.map((c) => c.name)).toEqual(
      expect.arrayContaining(['import_source_from_path', 'statement_source_from_path']),
    )
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking/import?source=s2')
  })

  it('drop_gnucash_xml_still_starts_gnucash_import: a GnuCash book goes to the import window, not the statement import', async () => {
    let drop: (paths: string[]) => void = () => undefined
    const opened: string[] = []
    const { router, client } = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking',
      handlers: openBookHandlers({
        import_source_from_path: () => ({
          source: 'g1',
          file_name: 'H.gnucash',
          format: 'gnucash',
        }),
        discard_import_source: () => ({}),
      }),
      platform: {
        onFileDrop: (h) => {
          drop = h
          return () => undefined
        },
        openImportWindow: (p) => {
          opened.push(p ?? '')
          return Promise.resolve()
        },
      },
    })
    await settle()
    drop(['/home/H.gnucash'])
    await settle()
    expect(opened).toEqual(['/home/H.gnucash'])
    expect(client.calls.some((c) => c.name === 'statement_source_from_path')).toBe(false)
    expect(router.currentRoute.value.fullPath).toBe('/accounts/checking')
  })

  it('a dropped file that is neither a book nor a statement shows the not-a-book message', async () => {
    let drop: (paths: string[]) => void = () => undefined
    await mountShell({
      mode: 'desktop',
      path: '/accounts/checking',
      handlers: openBookHandlers({
        import_source_from_path: failWith('import.not_a_gnucash_book'),
        statement_source_from_path: failWith('import.not_a_statement'),
      }),
      platform: {
        onFileDrop: (h) => {
          drop = h
          return () => undefined
        },
      },
    })
    await settle()
    drop(['/home/x.png'])
    await settle()
    expect(
      screen.getByText(
        "That's not a KuduCash book. To bring in data from GnuCash or your bank, use Import.",
      ),
    ).toBeTruthy()
  })

  it('shell state follows book_overview', async () => {
    const open = await mountShell({ path: '/' })
    expect(open.shell.state.kind).toBe('open')
    expect(open.router.currentRoute.value.path).toBe('/overview')
    expect(screen.getByRole('navigation', { name: 'Sidebar' })).toBeTruthy()
    open.unmount()

    const start = await mountShell({
      path: '/overview',
      handlers: { book_overview: failWith('session.missing') },
    })
    expect(start.router.currentRoute.value.path).toBe('/unlock')
    start.unmount()
    const desktop = await mountShell({
      mode: 'desktop',
      path: '/overview',
      handlers: { book_overview: failWith('session.missing') },
    })
    expect(desktop.shell.state.kind).toBe('start')
    expect(desktop.router.currentRoute.value.path).toBe('/start')
    desktop.unmount()

    const idle = await mountShell({
      path: '/accounts/checking',
      handlers: { book_overview: failWith('session.idle') },
    })
    expect(idle.shell.state.kind).toBe('unlock')
    expect(idle.router.currentRoute.value.fullPath).toBe('/unlock?next=/accounts/checking')
    idle.unmount()

    await mountShell({ handlers: openBookHandlers({ book_overview: failWith('app.book_closed') }) })
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe("KuduCash can't continue")
  })
})
