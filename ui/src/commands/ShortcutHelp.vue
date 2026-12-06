<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import ODialog from '@/design-system/components/ODialog.vue'
import OField from '@/design-system/components/OField.vue'
import OKbd from '@/design-system/components/OKbd.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { usePlatform } from '@/platform/platform'
import { usePrefsStore } from '@/stores/prefs'
import { useShellStore } from '@/stores/shell'
import { shortcutText, useCommandRegistry } from './registry'
import { isSingleKey, parseShortcut } from './shortcuts'

/** The shortcut help (UX-APP-SHELL 7.3), built from the registry. */
const props = defineProps<{ view: string | null }>()
const { t } = useI18n()
const shell = useShellStore()
const registry = useCommandRegistry()
const platform = usePlatform()
const prefs = usePrefsStore()
const filter = ref('')

interface Entry {
  id: string
  label: string
  shortcuts: string[]
  off: boolean
}
const entries = computed(() => {
  const q = filter.value.trim().toLocaleLowerCase()
  const all = registry.inContext(props.view).flatMap((c): (Entry & { view: boolean })[] => {
    const shortcuts = [c.shortcut, ...(c.extraShortcuts ?? [])]
      .map((s) => shortcutText(s, platform))
      .filter((s): s is string => s !== null)
    if (shortcuts.length === 0) return []
    const label = t(c.label, c.labelParams?.() ?? {})
    if (q && !label.toLocaleLowerCase().includes(q)) return []
    const off =
      !prefs.prefs.singleKeyShortcuts && shortcuts.every((s) => isSingleKey(parseShortcut(s)))
    return [{ id: c.id, label, shortcuts, off, view: c.context.startsWith('view:') }]
  })
  return { global: all.filter((e) => !e.view), view: all.filter((e) => e.view) }
})
</script>

<template>
  <ODialog v-model:open="shell.helpOpen" :title="t('command.help.title')">
    <div class="shortcut-help">
      <OField :label="t('command.help.filter')">
        <OTextInput v-model="filter" type="search" />
      </OField>
      <p v-if="!prefs.prefs.singleKeyShortcuts" class="shortcut-help__note">
        {{ t('command.help.single_key_off_hint') }}
      </p>
      <template v-for="section in ['global', 'view'] as const" :key="section">
        <section v-if="entries[section].length > 0" class="shortcut-help__section">
          <h3>{{ t(section === 'global' ? 'command.help.global' : 'command.help.view') }}</h3>
          <dl>
            <div
              v-for="e in entries[section]"
              :key="e.id"
              :data-command-id="e.id"
              class="shortcut-help__row"
              :class="{ 'shortcut-help__row--off': e.off }"
            >
              <dt>{{ e.label }}</dt>
              <dd>
                <OKbd v-for="s in e.shortcuts" :key="s" :shortcut="s" />
                <span v-if="e.off" class="shortcut-help__off">{{
                  t('command.help.single_key_off')
                }}</span>
              </dd>
            </div>
          </dl>
        </section>
      </template>
      <p v-if="entries.global.length + entries.view.length === 0">{{ t('command.help.none') }}</p>
    </div>
  </ODialog>
</template>

<style scoped>
.shortcut-help {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-4);
  max-block-size: calc(var(--o-space-9) * 8);
  overflow: auto;
}
.shortcut-help__note {
  margin: 0;
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
}
.shortcut-help__section h3 {
  margin: 0 0 var(--o-space-2);
  font-size: var(--o-text-sm);
  color: var(--o-color-text-muted);
}
.shortcut-help__section dl {
  margin: 0;
}
.shortcut-help__row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--o-space-4);
  padding-block: var(--o-space-2);
  border-block-end: 1px solid var(--o-color-border-subtle);
}
.shortcut-help__row dd {
  display: flex;
  gap: var(--o-space-2);
  margin: 0;
}
.shortcut-help__row--off dd {
  color: var(--o-color-text-muted);
}
.shortcut-help__off {
  font-size: var(--o-text-sm);
}
</style>
