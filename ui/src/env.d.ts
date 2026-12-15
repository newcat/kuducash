/// <reference types="vite/client" />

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
