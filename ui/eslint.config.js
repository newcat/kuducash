// @ts-check
import pluginVue from 'eslint-plugin-vue'
import globals from 'globals'
import tseslint from 'typescript-eslint'

const tauriImports = {
  paths: [],
  patterns: [
    {
      group: ['@tauri-apps/api', '@tauri-apps/api/*'],
      message: 'Only src/api/ and src/platform/ may use Tauri (docs/architecture.md).',
    },
  ],
}

export default tseslint.config(
  {
    ignores: [
      'dist/**',
      'dist-gallery/**',
      'node_modules/**',
      'src/lint-fixtures/**',
      'src/api/generated/**',
    ],
  },
  ...tseslint.configs.strictTypeChecked,
  ...pluginVue.configs['flat/recommended'],
  {
    files: ['**/*.{ts,vue,js,mjs}'],
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
      parserOptions: {
        parser: tseslint.parser,
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
        extraFileExtensions: ['.vue'],
      },
    },
    rules: {
      '@typescript-eslint/no-explicit-any': 'error',
      // Optional props typed in TypeScript are undefined when absent; that is the default.
      'vue/require-default-prop': 'off',
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
      ],
      'vue/no-v-html': 'error',
      'vue/multi-word-component-names': 'off',
      'vue/max-attributes-per-line': 'off',
      'vue/singleline-html-element-content-newline': 'off',
      'vue/html-self-closing': 'off',
      'vue/html-indent': 'off',
      'vue/html-closing-bracket-newline': 'off',
      'vue/multiline-html-element-content-newline': 'off',
      'no-eval': 'error',
      'no-implied-eval': 'error',
      'no-new-func': 'error',
      'no-restricted-properties': [
        'error',
        { property: 'innerHTML', message: 'Use text bindings (NFR-SECURITY AC17).' },
        { property: 'outerHTML', message: 'Use text bindings (NFR-SECURITY AC17).' },
        { property: 'insertAdjacentHTML', message: 'Use text bindings (NFR-SECURITY AC17).' },
        { object: 'document', property: 'write', message: 'Not allowed (NFR-SECURITY AC17).' },
      ],
      'no-restricted-globals': [
        'error',
        {
          name: 'parseFloat',
          message: 'Amounts are decimal strings (ADR 0005); use src/i18n/parse.',
        },
        {
          name: 'parseInt',
          message: 'Amounts are decimal strings (ADR 0005); use src/i18n/parse.',
        },
      ],
      'no-restricted-syntax': [
        'error',
        {
          selector: "CallExpression[callee.name='Number']",
          message: 'Amounts are decimal strings (ADR 0005); use src/i18n/parse.',
        },
        {
          selector: "MemberExpression[object.name='Number'][property.name=/^parse(Float|Int)$/]",
          message: 'Amounts are decimal strings (ADR 0005); use src/i18n/parse.',
        },
        {
          selector: "UnaryExpression[operator='+']",
          message: 'Amounts are decimal strings (ADR 0005); unary + converts to a number.',
        },
      ],
      'no-restricted-imports': ['error', tauriImports],
    },
  },
  {
    // Tests assert on known shapes and reject with ApiError-shaped values on purpose.
    files: ['**/*.test.ts', '**/*.test-d.ts', '**/*.perf.ts'],
    rules: {
      '@typescript-eslint/no-non-null-assertion': 'off',
      '@typescript-eslint/prefer-promise-reject-errors': 'off',
    },
  },
  {
    files: ['src/i18n/parse/**'],
    rules: { 'no-restricted-globals': 'off', 'no-restricted-syntax': 'off' },
  },
  {
    files: ['src/api/**', 'src/platform/**'],
    rules: { 'no-restricted-imports': 'off' },
  },
  {
    // Config files, scripts and the lint test's own fixtures are linted without type information.
    files: [
      '*.config.{ts,js}',
      'scripts/**',
      'eslint.config.js',
      'src/lint-fixtures/**',
      'public/**',
    ],
    ...tseslint.configs.disableTypeChecked,
  },
)
