import { PanelLeft } from '@lucide/vue'
import { h } from 'vue'
import KIconButton from './KIconButton.vue'

// UX-DESIGN-SYSTEM-AC12: an icon-only button without a label doesn't compile.
// @ts-expect-error label is required
h(KIconButton, { icon: PanelLeft })
h(KIconButton, { icon: PanelLeft, label: 'Toggle sidebar' })
