/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_GALLERY?: string
}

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
