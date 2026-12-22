import { cleanup, screen } from '@testing-library/vue'
import { afterEach, describe, expect, it } from 'vitest'
import { mountComponent } from '@/test/mount'
import KCombobox from './KCombobox.vue'

afterEach(cleanup)

describe('KCombobox', () => {
  it('NFR-I18N: the button that opens the list is named from the catalog', async () => {
    await mountComponent(KCombobox, {
      props: { modelValue: null, options: [], label: 'Currency' },
    })
    expect(screen.getByRole('button', { name: 'Show options' })).toBeTruthy()
  })
})
