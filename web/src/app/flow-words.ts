// One job: what the parts of a drawing are called for a person who hears it, in the page's language.
//
// React Flow names them in English, and says of its boxes that they move and are deleted, which is
// true of no drawing here.

import type { Edge, Node } from '@xyflow/react'
import { useMemo } from 'react'
import { useMessages } from '@/i18n'
import { sharedMessages } from './shared-messages'

export function useFlowWords() {
  const t = useMessages(sharedMessages)
  return useMemo(() => ({
    /** What React Flow asks for as `ariaLabelConfig`. */
    controls: {
      'node.a11yDescription.default': t('drawingBoxHint'),
      'node.a11yDescription.keyboardDisabled': t('drawingBoxHint'),
      'edge.a11yDescription.default': t('drawingLine'),
      'controls.ariaLabel': t('drawingControls'),
      'controls.zoomIn.ariaLabel': t('drawingZoomIn'),
      'controls.zoomOut.ariaLabel': t('drawingZoomOut'),
      'controls.fitView.ariaLabel': t('drawingFit'),
      'minimap.ariaLabel': t('drawingSmall'),
    },
    boxes: <N extends Node>(nodes: readonly N[]): N[] =>
      nodes.map(node => ({ ...node, domAttributes: { ...node.domAttributes, 'aria-roledescription': t('drawingBox') } })),
    /** `name` says what a line calls the box at its end. Without it the boxes, or a list beside the
     * drawing, say what the lines do, and a line is left to the eye. */
    lines: <E extends Edge>(edges: readonly E[], name?: (box: string) => string): E[] => edges.map(edge => ({
      ...edge, ariaLabel: name === undefined ? null : t('drawingLineBetween', { from: name(edge.source), to: name(edge.target) }),
      domAttributes: { ...edge.domAttributes, 'aria-roledescription': t('drawingLine'), ...name === undefined && { 'aria-hidden': true } },
    })),
  }), [t])
}
