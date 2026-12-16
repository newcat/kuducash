// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import { createMockClient } from '@/api/mock'
import { KuduCashError } from '@/api/errors'
import { dropStatement, startStatementImport } from './commands'

const Empty = { render: () => null }
const router = () =>
  createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:p(.*)*', component: Empty }],
  })
const source = { source: 's1', file_name: 'k.xml', format: 'camt053' }

describe('startStatementImport', () => {
  it('FEAT-IMPORT-BANK-AC1: opens the import view of the account', async () => {
    const r = router()
    const ask = vi.fn()
    await startStatementImport({ router: r, accountId: 'checking', ask })
    expect(r.currentRoute.value.fullPath).toBe('/accounts/checking/import')
    expect(ask).not.toHaveBeenCalled()
  })

  it('carries an existing source in the query', async () => {
    const r = router()
    await startStatementImport({ router: r, accountId: 'checking', source: 's1', ask: vi.fn() })
    expect(r.currentRoute.value.fullPath).toBe('/accounts/checking/import?source=s1')
  })

  it('palette_without_register_asks_for_the_account', async () => {
    const r = router()
    const ask = vi.fn()
    await startStatementImport({ router: r, accountId: null, ask })
    expect(ask).toHaveBeenCalledWith(null)
    expect(r.currentRoute.value.fullPath).toBe('/')
  })
})

describe('dropStatement', () => {
  const deps = (client: ReturnType<typeof createMockClient>, register: string | null) => ({
    client,
    router: router(),
    registerAccount: () => register,
    ask: vi.fn(),
    report: vi.fn(),
  })

  it('drop_statement_starts_import: the register account is the target', async () => {
    const client = createMockClient({ statement_source_from_path: () => source })
    const d = deps(client, 'checking')
    expect(await dropStatement('/home/k.xml', d)).toBe(true)
    expect(client.calls[0]).toEqual({
      name: 'statement_source_from_path',
      request: { path: '/home/k.xml' },
    })
    expect(d.router.currentRoute.value.fullPath).toBe('/accounts/checking/import?source=s1')
  })

  it('asks for the account when the register is not eligible', async () => {
    const client = createMockClient({ statement_source_from_path: () => source })
    const d = deps(client, null)
    expect(await dropStatement('/home/k.xml', d)).toBe(true)
    expect(d.ask).toHaveBeenCalledWith('s1')
  })

  it('drop_gnucash_book_still_starts_gnucash_import: a file that is no statement is not handled', async () => {
    const client = createMockClient({
      statement_source_from_path: () => {
        throw new KuduCashError('import.not_a_statement')
      },
    })
    const d = deps(client, 'checking')
    expect(await dropStatement('/home/book.gnucash', d)).toBe(false)
    expect(d.report).not.toHaveBeenCalled()
    expect(d.ask).not.toHaveBeenCalled()
  })

  it('reports other errors and counts the drop as handled', async () => {
    const client = createMockClient({
      statement_source_from_path: () => {
        throw new KuduCashError('import.too_large')
      },
    })
    const d = deps(client, 'checking')
    expect(await dropStatement('/home/k.xml', d)).toBe(true)
    expect(d.report).toHaveBeenCalled()
  })
})
