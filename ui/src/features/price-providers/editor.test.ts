// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import {
  canApprove,
  canRunTest,
  draftName,
  hostErrors,
  isDirty,
  parseHosts,
  TEMPLATE_SOURCE,
  toDto,
} from './editor'

describe('editor rules', () => {
  it('parseHosts: one per line, trimmed, blanks dropped', () => {
    expect(parseHosts('  api.a.example \n\n b.example\r\n')).toEqual(['api.a.example', 'b.example'])
    expect(parseHosts('')).toEqual([])
  })
  it('the template defines fetch', () => {
    expect(TEMPLATE_SOURCE).toContain('function fetch')
  })
  it('hostErrors finds the line of the named host, skipping blank lines', () => {
    const e = new KuduCashError('price_provider.invalid_host', { index: '1' })
    expect([...hostErrors(e, 'a.example\n\nhttps://b\nc.example')]).toEqual([
      [2, 'error.price_provider.invalid_host'],
    ])
    const addr = new KuduCashError('price_provider.host_is_address', { index: '0' })
    expect([...hostErrors(addr, '10.0.0.1')]).toEqual([[0, 'error.price_provider.host_is_address']])
  })
  it('hostErrors ignores other errors', () => {
    expect(hostErrors(new KuduCashError('price_provider.no_hosts'), '').size).toBe(0)
    expect(hostErrors(new KuduCashError('price_provider.invalid_host'), 'a').size).toBe(0)
  })
  it('canApprove and canRunTest', () => {
    expect(canApprove({ dirty: false })).toBe(true)
    expect(canApprove({ dirty: true })).toBe(false)
    expect(canRunTest({ isNew: true, approved: false })).toBe(true)
    expect(canRunTest({ isNew: false, approved: false })).toBe(false)
    expect(canRunTest({ isNew: false, approved: true })).toBe(true)
  })
  it('toDto and isDirty', () => {
    const d = { name: ' My bank ', hosts: 'a.example\n', source: 's' }
    expect(toDto(d)).toEqual({ name: 'My bank', allowed_hosts: ['a.example'], source: 's' })
    expect(isDirty(d, d)).toBe(false)
    expect(isDirty(d, { ...d, source: 't' })).toBe(true)
  })
  it('draftName names provider drafts only', () => {
    const data = { name: ' My bank ', hosts: '', source: '' }
    expect(draftName('/settings/price-providers/pp-1', data)).toBe('My bank')
    expect(draftName('/settings/price-providers/new', data)).toBe('My bank')
    expect(draftName('/accounts/checking', data)).toBeNull()
    expect(draftName('/settings/price-providers/pp-1', { payee: 'x' })).toBeNull()
  })
})
