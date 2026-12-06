import type en from './locales/en.json'

type Join<P extends string, K extends string> = P extends '' ? K : `${P}.${K}`

type FlatKeys<T, P extends string = ''> = {
  [K in keyof T & string]: T[K] extends string ? Join<P, K> : FlatKeys<T[K], Join<P, K>>
}[keyof T & string]

/** Every key of the English catalog. */
export type MessageKey = FlatKeys<typeof en>

/** Marks a catalog key stored in data (commands, error maps), so the catalog check finds it. */
export function msg<K extends MessageKey>(key: K): K {
  return key
}
