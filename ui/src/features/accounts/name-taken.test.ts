import { cleanup } from '@testing-library/vue'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import type { MockHandlers } from '@/api/mock'
import { held, settle } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { useNameTaken } from './name-taken'

afterEach(() => {
  cleanup()
})

async function open(
  handler: NonNullable<MockHandlers['account_name_free']>,
  except: string | null,
) {
  const name = ref('')
  const Probe = defineComponent(() => {
    const taken = useNameTaken(
      () => name.value,
      () => null,
      () => except,
    )
    return () => h('output', taken.value ?? '')
  })
  const m = await mountComponent(Probe, { handlers: { account_name_free: handler } })
  const type = async (text: string) => {
    name.value = text
    // The watcher runs first; then settle() calls the debounced check.
    await nextTick()
    await settle()
  }
  return { ...m, type, shown: () => document.querySelector('output')?.textContent }
}

describe('useNameTaken', () => {
  it('leaves out the account that is being edited', async () => {
    const m = await open(() => false, 'a-1')
    await m.type('Savings')
    expect(m.client.calls.map((c) => c.request)).toEqual([
      { name: 'Savings', parent: null, except: 'a-1' },
    ])
    expect(m.shown()).toBe('Savings')
  })

  it('ignores an answer about a name that has since changed', async () => {
    const first = held<boolean>()
    const m = await open((r) => (r.name === 'Old' ? first.promise : true), null)
    await m.type('Old')
    await m.type('New')
    expect(m.client.calls).toHaveLength(2)
    first.resolve(false)
    await settle()
    expect(m.shown()).toBe('')
  })
})
