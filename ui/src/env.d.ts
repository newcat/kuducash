/// <reference types="vite/client" />

/** A Markdown file built into HTML at build time (`ui/vite.guide.ts`); `source` is the file. */
declare module '*.md?guide' {
  const guide: { html: string; source: string }
  export default guide
}

interface ImportMetaEnv {
  readonly VITE_GALLERY?: string
}

/** The KuduCash version, from the workspace Cargo.toml at build time. */
declare const __KUDUCASH_VERSION__: string

interface ImportMeta {
  readonly env: ImportMetaEnv
}

// For ESLint's type-aware rules, which read .vue imports through plain TypeScript;
// vue-tsc resolves the real component types.
declare module '*.vue' {
  import type { DefineComponent } from 'vue'
  const component: DefineComponent
  export default component
}
