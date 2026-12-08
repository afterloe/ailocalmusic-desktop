import type { ReactNode } from 'react'
import { createPortal } from 'react-dom'

/**
 * Portals overlays to <body>.
 *
 * Page containers run the `page-in` animation with `both` fill mode, so their
 * final `transform` keeps a containing block alive. `position: fixed` children
 * then size themselves against the (very tall) page instead of the viewport and
 * end up centered far below the visible area. Portaling to <body> anchors
 * dialogs to the viewport no matter where they are rendered from.
 */
export function dialogPortal(node: ReactNode): ReactNode {
  return createPortal(node, document.body)
}
