import { onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { useClient } from '@/api'
import { debounce } from '@/lib/debounce'

/**
 * The duplicate check of an account name while it is typed (FEAT-ACCOUNTS 2.1): the core
 * compares the names. `name` is trimmed, and '' asks nothing; `except` is the account that
 * is being edited. Returns the name that is taken, or `null`.
 */
export function useNameTaken(
  name: () => string,
  parent: () => string | null,
  except: () => string | null,
): Readonly<Ref<string | null>> {
  const client = useClient()
  const taken = ref<string | null>(null)
  const check = debounce((asked: string, inside: string | null) => {
    void client
      .call(
        'account_name_free',
        { parent: inside, name: asked, except: except() },
        { background: true },
      )
      .then((free) => {
        // An answer about what has since changed is ignored.
        if (!free && name() === asked && parent() === inside) taken.value = asked
      })
      .catch(() => undefined)
  }, 150)
  watch([name, parent], ([asked, inside]) => {
    check.cancel()
    taken.value = null
    if (asked !== '') check(asked, inside)
  })
  onBeforeUnmount(() => {
    check.cancel()
  })
  return taken
}
