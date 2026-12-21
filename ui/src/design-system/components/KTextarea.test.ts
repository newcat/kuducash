import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, ref } from 'vue'
import { mountComponent } from '@/test/mount'
import KField from './KField.vue'
import KTextarea from './KTextarea.vue'

afterEach(cleanup)

const Host = defineComponent({
  components: { KTextarea, KField },
  props: {
    variant: { type: String, default: undefined },
    highlight: { type: Number, default: undefined },
    start: { type: String, default: '' },
  },
  setup(props) {
    const text = ref(props.start)
    return { text }
  },
  template: `<div>
    <KField label="Script"><KTextarea v-model="text" :variant="variant" :highlight-line="highlight" label="Script" /></KField>
    <button type="button">Next</button>
    <output data-testid="model">{{ text }}</output>
  </div>`,
})
const field = () => screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Script' })

describe('KTextarea', () => {
  it('FEAT-PRICE-PROVIDERS-AC21: Tab inserts two spaces and keeps focus (code variant)', async () => {
    await mountComponent(Host, { props: { variant: 'code', start: 'a' } })
    const el = field()
    await userEvent.click(el)
    el.setSelectionRange(1, 1)
    await userEvent.keyboard('{Tab}')
    expect(el.value).toBe('a  ')
    expect(screen.getByTestId('model').textContent).toBe('a  ')
    expect(document.activeElement).toBe(el)
  })

  it('FEAT-PRICE-PROVIDERS-AC21: Escape then Tab moves focus to the next control', async () => {
    await mountComponent(Host, { props: { variant: 'code', start: 'a' } })
    await userEvent.click(field())
    await userEvent.keyboard('{Escape}{Tab}')
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Next' }))
    expect(field().value).toBe('a')
  })

  it('FEAT-PRICE-PROVIDERS-AC21: highlightLine marks that line in the gutter and the text', async () => {
    const { container } = await mountComponent(Host, {
      props: { variant: 'code', highlight: 7, start: 'l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8' },
    })
    const marked = container.querySelectorAll('[data-highlighted]')
    expect(marked.length).toBeGreaterThan(0)
    expect(container.querySelector('.k-textarea__number[data-highlighted]')?.textContent).toBe('7')
    expect(container.querySelectorAll('.k-textarea__number')).toHaveLength(8)
  })

  it.each([undefined, 'code'])(
    'FEAT-PRICE-PROVIDERS-AC21: Enter inserts a line break (%s)',
    async (variant) => {
      await mountComponent(Host, { props: { variant, start: 'a' } })
      await userEvent.click(field())
      field().setSelectionRange(1, 1)
      await userEvent.keyboard('{Enter}b')
      expect(field().value).toBe('a\nb')
    },
  )

  it('the plain variant keeps Tab for moving on and has no gutter', async () => {
    const { container } = await mountComponent(Host, { props: { start: 'a' } })
    await userEvent.click(field())
    await userEvent.keyboard('{Tab}')
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Next' }))
    expect(container.querySelector('.k-textarea__number')).toBeNull()
    expect(field().getAttribute('rows')).toBe('4')
  })

  it('the code variant turns spellcheck off', async () => {
    await mountComponent(Host, { props: { variant: 'code' } })
    expect(field().getAttribute('spellcheck')).toBe('false')
  })

  it('FEAT-PRICE-PROVIDERS-AC21: leaving the field after Escape forgets it, so a later Tab indents', async () => {
    await mountComponent(Host, { props: { variant: 'code', start: 'a' } })
    const el = field()
    await userEvent.click(el)
    await userEvent.keyboard('{Escape}')
    el.blur()
    await userEvent.click(el)
    el.setSelectionRange(1, 1)
    await userEvent.keyboard('{Tab}')
    expect(el.value).toBe('a  ')
    expect(document.activeElement).toBe(el)
  })
})
