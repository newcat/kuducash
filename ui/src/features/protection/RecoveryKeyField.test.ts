import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { testGlobal } from '@/test/global'
import { settle } from '@/test/shell'
import RecoveryKeyField from './RecoveryKeyField.vue'

const VECTOR = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'

function setup() {
  const valid = ref(false)
  const Host = defineComponent(
    () => () =>
      h(RecoveryKeyField, {
        valid: valid.value,
        'onUpdate:valid': (v: boolean) => (valid.value = v),
      }),
  )
  render(Host, { global: testGlobal() })
  return { valid, input: screen.getByLabelText<HTMLInputElement>('Recovery key') }
}

describe('RecoveryKeyField', () => {
  afterEach(cleanup)

  it('NFR-SECURITY-AC5: a pasted lower-case key without hyphens is grouped and valid', async () => {
    const { valid, input } = setup()
    input.focus()
    await userEvent.paste(VECTOR.toLowerCase().replaceAll('-', ''))
    await settle()
    expect(input.value).toBe(VECTOR)
    expect(valid.value).toBe(true)
    expect(input.getAttribute('autocomplete')).toBe('off')
  })

  it('NFR-SECURITY-AC5, FEAT-UNLOCK-AC6: one changed character shows the typo message and stays invalid', async () => {
    const { valid, input } = setup()
    input.focus()
    await userEvent.paste(VECTOR.replace('4RPK', '5RPK'))
    await settle()
    expect(screen.getByText('This recovery key has a typo. Check each group.')).toBeTruthy()
    expect(valid.value).toBe(false)
  })

  it('a character a key never has names its group while typing', async () => {
    const { valid, input } = setup()
    await userEvent.type(input, '0C51-26U')
    await settle()
    expect(screen.getByText('This recovery key has a typo. Check group 2.')).toBeTruthy()
    expect(valid.value).toBe(false)
  })

  it('an incomplete key shows no error yet', async () => {
    const { input } = setup()
    await userEvent.type(input, '0c51 26')
    await settle()
    expect(input.value).toBe('0C51-26')
    expect(screen.queryByText(/typo/)).toBeNull()
  })
})
