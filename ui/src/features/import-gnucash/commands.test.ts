import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory } from 'vue-router'
import { beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import { createMockClient } from '@/api/mock'
import { createFakePlatform } from '@/platform/fake'
import { createKuduCashRouter } from '@/shell/router'
import { useShellStore } from '@/stores/shell'
import { BOOK } from '@/test/shell'
import { dropOnOpenWindow, importGnucashCommand } from './commands'

function setup(mode: 'desktop' | 'web', state: 'open' | 'start') {
  setActivePinia(createPinia())
  const shell = useShellStore()
  if (state === 'open') shell.opened(BOOK, { mode: 'desktop', path: '/b/H.kuducash', name: 'H' })
  else shell.toStart()
  const router = createKuduCashRouter(createMemoryHistory())
  const opened: (string | null)[] = []
  const platform = createFakePlatform({
    mode,
    openImportWindow: (path) => {
      opened.push(path)
      return Promise.resolve()
    },
  })
  const pushed: unknown[] = []
  router.push = (to) => {
    pushed.push(to)
    return Promise.resolve()
  }
  const reported: unknown[] = []
  const cmd = importGnucashCommand({ router, shell, platform, report: (e) => reported.push(e) })
  return { cmd, opened, pushed, reported }
}

describe('book.importGnucash', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('FEAT-IMPORT-GNUCASH-AC1: book.importGnucash from an open book opens a new window', async () => {
    const { cmd, opened, pushed } = setup('desktop', 'open')
    expect(cmd.available()).toBe(true)
    await cmd.run()
    expect(opened).toEqual([null])
    expect(pushed).toEqual([])
  })

  it('on the start screen it opens step 1 here', async () => {
    const { cmd, opened, pushed } = setup('web', 'start')
    expect(cmd.available()).toBe(true)
    await cmd.run()
    expect(pushed).toEqual(['/start/import'])
    expect(opened).toEqual([])
  })

  it("isn't available in web mode with a book open (FEAT-IMPORT-GNUCASH 15)", () => {
    expect(setup('web', 'open').cmd.available()).toBe(false)
  })
})

describe('a file dropped on an open window', () => {
  it('FEAT-IMPORT-GNUCASH-AC1: a GnuCash book opens the import in a new window; the source here is discarded', async () => {
    const client = createMockClient(
      {
        import_source_from_path: () => ({
          source: 's-1',
          file_name: 'H.gnucash',
          format: 'gnucash_xml',
        }),
        discard_import_source: () => ({}),
      },
      'desktop',
    )
    const opened: (string | null)[] = []
    const messages: string[] = []
    const platform = createFakePlatform({
      mode: 'desktop',
      openImportWindow: (p) => {
        opened.push(p)
        return Promise.resolve()
      },
    })
    const recognised = await dropOnOpenWindow('/home/anna/H.gnucash', {
      client,
      platform,
      notBook: () => messages.push('4.4'),
      report: () => undefined,
    })
    expect(recognised).toBe(true)
    expect(opened).toEqual(['/home/anna/H.gnucash'])
    expect(client.calls.map((c) => c.name)).toEqual([
      'import_source_from_path',
      'discard_import_source',
    ])
    expect(messages).toEqual([])
  })

  it('anything else shows the FEAT-BOOK-CREATE 4.4 message', async () => {
    const client = createMockClient(
      {
        import_source_from_path: () => {
          throw new KuduCashError('import.not_a_gnucash_book')
        },
      },
      'desktop',
    )
    const messages: string[] = []
    const opened: (string | null)[] = []
    const recognised = await dropOnOpenWindow('/home/anna/x.pdf', {
      client,
      platform: createFakePlatform({
        mode: 'desktop',
        openImportWindow: (p) => {
          opened.push(p)
          return Promise.resolve()
        },
      }),
      notBook: () => messages.push('4.4'),
      report: () => undefined,
    })
    expect(recognised).toBe(false)
    expect(messages).toEqual(['4.4'])
    expect(opened).toEqual([])
  })
})
