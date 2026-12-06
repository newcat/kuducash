import { nextTick, readonly, ref } from 'vue'

const message = ref('')

/** The text of the shell's polite live region (UX-APP-SHELL 10.2). */
export const announcement = readonly(message)

/** Announces `text` politely; the same text twice is announced twice. */
export function announce(text: string): void {
  message.value = ''
  void nextTick(() => {
    message.value = text
  })
}
