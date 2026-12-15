import { render, screen } from '@testing-library/vue'
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import type { FieldDiff } from './diff'
import FieldChanges from './FieldChanges.vue'

describe('FieldChanges', () => {
  it('the before value is struck through and has the was/now text', () => {
    const diff: FieldDiff = {
      kind: 'changed',
      fields: [
        {
          label: 'history.field.name',
          before: { kind: 'text', text: 'Food' },
          after: { kind: 'text', text: 'Groceries' },
        },
      ],
      lines: [],
    }
    render(FieldChanges, { props: { diff }, global: { plugins: [createKuduCashI18n('en')] } })
    const before = screen.getByText('Food')
    expect(before.closest('del')).not.toBeNull()
    expect(screen.getByText('was Food, now Groceries')).toBeTruthy()
    expect(screen.getByText('Name')).toBeTruthy()
  })
})
