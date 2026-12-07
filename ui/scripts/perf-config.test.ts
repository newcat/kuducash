// @vitest-environment node
import { describe, expect, it } from 'vitest'
import checkConfig from '../vitest.config'
import perfConfig from '../vitest.perf.config'

describe('hot-path tests', () => {
  it('NFR-PERFORMANCE-AC4: just check (vitest.config) never runs *.perf.ts; test:perf runs only them', () => {
    expect(checkConfig.test?.exclude).toContain('**/*.perf.ts')
    expect(checkConfig.test?.include?.some((p) => p.endsWith('.perf.ts'))).toBe(false)
    expect(perfConfig.test?.include).toEqual(['src/**/*.perf.ts'])
  })
})
