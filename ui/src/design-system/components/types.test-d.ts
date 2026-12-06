import { PanelLeft } from '@lucide/vue'
import { h } from 'vue'
import OIconButton from './OIconButton.vue'

// UX-DESIGN-SYSTEM-AC12: an icon-only button without a label doesn't compile.
// @ts-expect-error label is required
h(OIconButton, { icon: PanelLeft })
h(OIconButton, { icon: PanelLeft, label: 'Toggle sidebar' })
