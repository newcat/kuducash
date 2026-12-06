import { ref, watch, type Ref } from 'vue'
import { readBookState, stringList, writeBookState } from '@/stores/book-storage'

const MAX = 5

/** The last commands and destinations used in this book (UX-APP-SHELL 6.2), newest first. */
export function useRecent(bookId: Ref<string | null>): {
  items: Ref<readonly string[]>
  push(id: string): void
} {
  const items = ref<readonly string[]>([])
  watch(
    bookId,
    (id) => {
      items.value = id ? (stringList(readBookState(id).recent) ?? []).slice(0, MAX) : []
    },
    { immediate: true },
  )
  return {
    items,
    push(id: string) {
      items.value = [id, ...items.value.filter((x) => x !== id)].slice(0, MAX)
      if (bookId.value) writeBookState(bookId.value, { recent: [...items.value] })
    },
  }
}
