import type { KeyInput } from '@/api/generated/types'
import { checkRecoveryKey, formatRecoveryKeyInput } from './recovery-key'

/**
 * "Current passphrase or recovery key" (FEAT-BOOK-ENCRYPTION 5.1, 8.1): text that is a
 * valid recovery key is sent as one, in its grouped form; anything else is a passphrase.
 */
export async function toKeyInput(text: string): Promise<KeyInput> {
  const grouped = formatRecoveryKeyInput(text.trim(), 0).text
  if ((await checkRecoveryKey(grouped)).valid)
    return { kind: 'recovery_key', recovery_key: grouped }
  return { kind: 'passphrase', passphrase: text }
}
