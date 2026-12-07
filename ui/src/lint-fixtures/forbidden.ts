// Test input for src/lint.test.ts: every line breaks a lint rule on purpose.
import { invoke } from '@tauri-apps/api/core' // expect: no-restricted-imports

export function forbidden(el: HTMLElement, s: string, a: string): unknown {
  el.innerHTML = s // expect: no-restricted-properties
  eval(s) // expect: no-eval
  const f = new Function(s) // expect: no-new-func
  document.write(s) // expect: no-restricted-properties
  const x = parseFloat(a) // expect: no-restricted-globals
  const y = Number(a) // expect: no-restricted-syntax
  const z = Number.parseFloat(a) // expect: no-restricted-syntax
  const w = +a // expect: no-restricted-syntax
  return [invoke, f, x, y, z, w]
}
