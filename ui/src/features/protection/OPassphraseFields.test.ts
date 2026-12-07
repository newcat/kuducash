import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { clientKey } from '@/api'
import { createMockClient } from '@/api/mock'
import type { StrengthDto } from '@/api/generated/types'
import { testGlobal } from '@/test/global'
import { settle } from '@/test/shell'
import OPassphraseFields from './OPassphraseFields.vue'

const WEAK: StrengthDto = {
  score: 1,
  weak: true,
  warning: 'strength.warning.common_password',
  suggestions: ['strength.suggestion.add_another_word'],
}
const STRONG: StrengthDto = { score: 4, weak: false, warning: null, suggestions: [] }

function setup(estimate: (p: string) => StrengthDto = (p) => (p.length > 15 ? STRONG : WEAK)) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const client = createMockClient({
    estimate_passphrase: (r) => estimate(r.passphrase),
  })
  const valid = ref(false)
  const fields = ref<InstanceType<typeof OPassphraseFields> | null>(null)
  const Host = defineComponent(
    () => () =>
      h(OPassphraseFields, {
        ref: fields,
        bookName: 'Haushalt',
        fileName: 'Haushalt.ocash',
        valid: valid.value,
        'onUpdate:valid': (v: boolean) => (valid.value = v),
      }),
  )
  const global = testGlobal()
  render(Host, {
    global: {
      ...global,
      plugins: [...global.plugins, pinia],
      provide: { ...global.provide, [clientKey as symbol]: client },
    },
  })
  return { client, valid, fields, pinia }
}

const passphrase = () => screen.getByLabelText('Passphrase')
const repeat = () => screen.getByLabelText('Repeat passphrase')

async function typeBoth(text: string) {
  await userEvent.type(passphrase(), text)
  await userEvent.type(repeat(), text)
  await new Promise((r) => setTimeout(r, 200))
  await settle()
}

describe('OPassphraseFields', () => {
  beforeEach(() => {
    localStorage.clear()
    sessionStorage.clear()
  })
  afterEach(cleanup)

  it('ready() waits for the pending estimate, so a submit right after typing is not lost', async () => {
    const { fields, valid } = setup()
    await userEvent.type(passphrase(), 'glacier tulip mortar violin')
    await userEvent.type(repeat(), 'glacier tulip mortar violin')
    // Still inside the debounce: not valid yet, but ready() fetches the estimate now.
    expect(valid.value).toBe(false)
    expect(await fields.value?.ready()).toBe(true)
  })

  it('FEAT-BOOK-ENCRYPTION-AC17: weak passphrase keeps valid false until acknowledged', async () => {
    const { valid } = setup()
    await typeBoth('Password1234!')
    expect(screen.getByText(/This passphrase is easy to guess/)).toBeTruthy()
    expect(valid.value).toBe(false)
    await userEvent.click(
      screen.getByRole('checkbox', { name: 'I understand, use this passphrase anyway' }),
    )
    expect(valid.value).toBe(true)
    // Changing the passphrase asks again.
    await userEvent.type(passphrase(), 'x')
    await new Promise((r) => setTimeout(r, 200))
    await settle()
    expect(valid.value).toBe(false)
  })

  it('FEAT-BOOK-ENCRYPTION-AC17: mismatch error appears only after leaving the repeat field', async () => {
    const { valid } = setup()
    await userEvent.type(passphrase(), 'glacier tulip mortar violin')
    await userEvent.type(repeat(), 'glacier tulip')
    expect(screen.queryByText(/don't match/)).toBeNull()
    await userEvent.tab()
    expect(
      screen.getByText("The passphrases don't match. Type the same passphrase twice."),
    ).toBeTruthy()
    expect(valid.value).toBe(false)
    await userEvent.click(repeat())
    await userEvent.type(repeat(), ' mortar violin')
    await new Promise((r) => setTimeout(r, 200))
    await settle()
    expect(screen.queryByText(/don't match/)).toBeNull()
    expect(valid.value).toBe(true)
  })

  it('NFR-SECURITY-AC2: Password1234! for book Haushalt shows the warning and a translated suggestion', async () => {
    const { client } = setup()
    await typeBoth('Password1234!')
    const call = client.calls.find((c) => c.name === 'estimate_passphrase')
    expect(call?.request).toEqual({
      passphrase: 'Password1234!',
      book_name: 'Haushalt',
      file_name: 'Haushalt.ocash',
    })
    expect(screen.getByText('This is a commonly used password.')).toBeTruthy()
    expect(screen.getByText('Add another word or two. Uncommon words are better.')).toBeTruthy()
  })

  it('a strong passphrase shows no warning', async () => {
    const { valid } = setup()
    await typeBoth('glacier tulip mortar violin')
    expect(screen.queryByText(/easy to guess/)).toBeNull()
    expect(valid.value).toBe(true)
  })

  it('NFR-SECURITY-AC3: a one-character passphrase is valid once acknowledged; empty is not', async () => {
    const { valid, fields } = setup()
    fields.value?.showErrors()
    await settle()
    expect(screen.getByText('Enter a passphrase.')).toBeTruthy()
    expect(valid.value).toBe(false)
    await typeBoth('x')
    expect(valid.value).toBe(false)
    await userEvent.click(
      screen.getByRole('checkbox', { name: 'I understand, use this passphrase anyway' }),
    )
    expect(valid.value).toBe(true)
    expect(fields.value?.value()).toBe('x')
  })

  it('NFR-SECURITY-AC4: the strength label is text next to the bar', async () => {
    setup()
    await typeBoth('glacier tulip mortar violin')
    expect(screen.getByText('Very strong')).toBeTruthy()
    expect(document.querySelector('.passphrase__bar')?.getAttribute('aria-hidden')).toBe('true')
    expect(
      screen.getByText('Tip: four or more unrelated words make a strong, memorable passphrase.'),
    ).toBeTruthy()
  })

  it('the show toggle reveals the text; autocomplete is new-password', async () => {
    setup()
    expect(passphrase().getAttribute('type')).toBe('password')
    expect(passphrase().getAttribute('autocomplete')).toBe('new-password')
    await userEvent.click(screen.getByRole('button', { name: 'Show passphrase' }))
    expect(passphrase().getAttribute('type')).toBe('text')
    expect(repeat().getAttribute('type')).toBe('text')
  })

  it('NFR-SECURITY-AC20: no passphrase in pinia, query cache or storage after typing', async () => {
    const { pinia, fields } = setup()
    await typeBoth('glacier tulip mortar violin')
    const secret = 'glacier tulip mortar violin'
    expect(JSON.stringify(pinia.state.value)).not.toContain(secret)
    const stored = (st: Storage) => Object.keys(st).map((k) => `${k}=${st.getItem(k) ?? ''}`)
    expect(stored(localStorage).join('\n')).not.toContain(secret)
    expect(stored(sessionStorage).join('\n')).not.toContain(secret)
    fields.value?.clear()
    await settle()
    expect((passphrase() as HTMLInputElement).value).toBe('')
    expect((repeat() as HTMLInputElement).value).toBe('')
  })
})
