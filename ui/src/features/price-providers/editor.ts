import type { PriceProviderDto, ProviderDraftDto } from '@/api/generated/types'
import type { KuduCashError } from '@/api/errors'
import { msg, type MessageKey } from '@/i18n/msg'

/** Where the editor lives; a draft's route is this path plus the provider id, or `/new`. */
export const EDITOR_PATH = '/settings/price-providers'

/** What the editor's fields hold. The hosts stay one text, so line numbers keep their place. */
export interface EditorDraft {
  name: string
  hosts: string
  source: string
}

/** A new provider starts from this script (FEAT-PRICE-PROVIDERS 3.2). */
export const TEMPLATE_SOURCE = `-- A price provider is a short script. KuduCash calls fetch once for each
-- security or currency that uses it. How to write one: open "How to write a provider"
-- in Settings, under Price providers.
function fetch(commodity, request)
  -- commodity.symbol   the symbol, for example "VWCE"
  -- commodity.params   the parameters you set for it
  -- request.currency   the currency KuduCash would like
  -- request.date       the day, for example "2026-12-21"
  -- To ask a website, use http.get("https://...") and list its host above.
  return { price = decimal("98.41"), currency = request.currency, date = request.date }
end
`

export const EMPTY_DRAFT: EditorDraft = { name: '', hosts: '', source: TEMPLATE_SOURCE }

/** One host per line, trimmed, blank lines dropped. */
export function parseHosts(text: string): string[] {
  return text
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l !== '')
}

export function draftOf(
  p: Pick<PriceProviderDto, 'name' | 'allowed_hosts' | 'source'>,
): EditorDraft {
  return { name: p.name, hosts: p.allowed_hosts.join('\n'), source: p.source }
}

export function toDto(d: EditorDraft): ProviderDraftDto {
  return { name: d.name.trim(), allowed_hosts: parseHosts(d.hosts), source: d.source }
}

export function isDirty(a: EditorDraft, b: EditorDraft): boolean {
  return a.name !== b.name || a.hosts !== b.hosts || a.source !== b.source
}

export function isEditorDraft(d: unknown): d is EditorDraft {
  if (typeof d !== 'object' || d === null) return false
  const o = d as Record<string, unknown>
  return typeof o.name === 'string' && typeof o.hosts === 'string' && typeof o.source === 'string'
}

/** The name a kept draft is listed under when asking to discard it (UX-APP-SHELL 4.7). */
export function draftName(route: string, data: unknown): string | null {
  if (!route.startsWith(`${EDITOR_PATH}/`) || !isEditorDraft(data)) return null
  return data.name.trim()
}

/** A count or position from an error's parameters; null when it isn't a whole number. */
export function wholeNumber(text: string | undefined): number | null {
  return text !== undefined && /^\d{1,9}$/.test(text)
    ? text.split('').reduce((n, c) => n * 10 + (c.charCodeAt(0) - 48), 0)
    : null
}

const HOST_ERRORS = {
  'price_provider.invalid_host': msg('error.price_provider.invalid_host'),
  'price_provider.host_is_address': msg('error.price_provider.host_is_address'),
} as const satisfies Record<string, MessageKey>

/**
 * The inline error of a host line (P8). The core names the host by its position among the
 * non-blank lines; this finds that line in the text. Other errors give no entries.
 */
export function hostErrors(error: KuduCashError, hostsText: string): Map<number, MessageKey> {
  const out = new Map<number, MessageKey>()
  const key = (HOST_ERRORS as Record<string, MessageKey | undefined>)[error.code]
  const index = wholeNumber(error.params.index)
  if (key === undefined || index === null) return out
  let seen = -1
  const lines = hostsText.split('\n')
  for (let i = 0; i < lines.length; i++) {
    if ((lines[i] ?? '').trim() === '') continue
    seen++
    if (seen === index) {
      out.set(i, key)
      break
    }
  }
  return out
}

/** Approving covers the saved version only, so unsaved edits block it (FEAT-PRICE-PROVIDERS 3.5). */
export function canApprove(s: { dirty: boolean }): boolean {
  return !s.dirty
}

/** A test may run when the saved provider is approved here, or the provider is new (3.4). */
export function canRunTest(s: { isNew: boolean; approved: boolean }): boolean {
  return s.isNew || s.approved
}
