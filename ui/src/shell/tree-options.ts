import type { ComboOption } from '@/design-system/components/menu'
import type { Tree, TreeGroup, TreeGroupNodes, TreeNode } from './tree'

/**
 * Tree options (UX-DESIGN-SYSTEM 11) for the accounts `keep` accepts, in sidebar order. Every
 * ancestor that isn't kept itself but has a kept descendant listed while browsing becomes a
 * heading row, so the indentation keeps its context. A kept account that is hidden, or under a
 * hidden ancestor, is listed only when typed for, with `hiddenHint` (FEAT-REGISTER 5.2 item 4);
 * a `hiddenHint` of null lists hidden accounts like any other.
 */
export function treeComboOptions(
  tree: Tree,
  keep: (n: TreeNode) => boolean,
  opts: {
    hiddenHint: string | null
    groupLabel?: (g: TreeGroup) => string
    /** The groups in the order to list them; the tree's own order by default. */
    groups?: readonly TreeGroupNodes[]
  },
): ComboOption<string>[] {
  const out: ComboOption<string>[] = []
  /** Lists a node's subtree; returns whether anything in it is listed while browsing. */
  const walk = (n: TreeNode, group: string | undefined, hiddenAbove: boolean): boolean => {
    const hidden = opts.hiddenHint !== null && (hiddenAbove || n.hidden)
    const base = {
      value: n.id,
      label: n.name,
      path: n.path,
      depth: n.depth,
      ...(group === undefined ? {} : { group }),
    }
    const at = out.length
    let browsable = false
    if (keep(n)) {
      out.push(hidden ? { ...base, untilTyped: true, hint: opts.hiddenHint ?? '' } : base)
      browsable = !hidden
    }
    let below = false
    for (const c of n.childIds) {
      const child = tree.byId.get(c)
      if (child && walk(child, group, hidden)) below = true
    }
    if (!keep(n) && below) out.splice(at, 0, { ...base, heading: true })
    return browsable || below
  }
  for (const g of opts.groups ?? tree.groups) {
    const label = opts.groupLabel?.(g.group)
    for (const r of g.roots) walk(r, label, false)
  }
  return out
}
