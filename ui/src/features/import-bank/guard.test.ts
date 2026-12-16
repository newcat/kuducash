// @vitest-environment node
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { confirmDiscard } from '@/shell/session'
import { confirmDiscardImport, importGuard } from './guard'

beforeEach(() => {
  setActivePinia(createPinia())
  importGuard.dirty.value = false
  importGuard.request.value = null
})

describe('the import leave guard', () => {
  it('FEAT-IMPORT-BANK-AC26: nothing is asked without decisions', async () => {
    await expect(confirmDiscardImport()).resolves.toBe(true)
    expect(importGuard.request.value).toBeNull()
  })

  it('FEAT-IMPORT-BANK-AC26: with decisions the answer decides, and a second question cancels the first', async () => {
    importGuard.dirty.value = true
    const first = confirmDiscardImport()
    const second = confirmDiscardImport()
    await expect(first).resolves.toBe(false)
    importGuard.request.value?.answer(true)
    await expect(second).resolves.toBe(true)
    expect(importGuard.request.value).toBeNull()
  })

  it("FEAT-IMPORT-BANK-AC26: the shell's close and lock checks ask it too", async () => {
    importGuard.dirty.value = true
    const closing = confirmDiscard()
    expect(importGuard.request.value).not.toBeNull()
    importGuard.request.value?.answer(false)
    await expect(closing).resolves.toBe(false)
    importGuard.dirty.value = false
    await expect(confirmDiscard()).resolves.toBe(true)
  })
})
