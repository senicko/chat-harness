import { truncateWithEllipsis } from "@/lib/format-text"

export interface Point {
  x: number
  y: number
}

export interface Size {
  width: number
  height: number
}

/** A node placed by its center. */
export type Box = Point & Size

/** An area by its top left corner and size. */
export type Rect = Point & Size

const NODE_HEIGHT = 24
const MAX_NODE_LABEL = 32

const CHARACTER_WIDTH = 6.6
const NODE_PADDING = 10
/** Gap kept between the borders of neighbouring nodes. */
export const NODE_GAP = 10

const EDGE_LABEL_CHARACTER_WIDTH = 5.5
const EDGE_LABEL_HEIGHT = 12
const EDGE_LABEL_MARGIN = 8

/** The shortest visible arrow between two node borders. */
const MIN_ARROW_LENGTH = 28

/** The gap that the arrow head leaves before its target. */
const ARROW_GAP = 3

/** The text a node shows for a name, shortened when it is long. */
export function nodeLabel(name: string) {
  return truncateWithEllipsis(name, MAX_NODE_LABEL)
}

/** The size of a node that shows a label in the graph font. */
export function nodeSize(label: string): Size {
  return {
    width: Array.from(label).length * CHARACTER_WIDTH + NODE_PADDING * 2,
    height: NODE_HEIGHT,
  }
}

/** The smallest rectangle around the boxes, as its top left corner and size. */
export function bounds(boxes: Iterable<Box>): Rect {
  let left = Infinity
  let top = Infinity
  let right = -Infinity
  let bottom = -Infinity

  for (const box of boxes) {
    left = Math.min(left, box.x - box.width / 2)
    top = Math.min(top, box.y - box.height / 2)
    right = Math.max(right, box.x + box.width / 2)
    bottom = Math.max(bottom, box.y + box.height / 2)
  }

  if (left > right) {
    return { x: 0, y: 0, width: 0, height: 0 }
  }

  return { x: left, y: top, width: right - left, height: bottom - top }
}

/** Where a line from a point toward the center of a box meets the box border, plus a gap. */
export function borderPoint(from: Point, to: Box, gap = 3): Point {
  const dx = from.x - to.x
  const dy = from.y - to.y

  if (dx === 0 && dy === 0) {
    return { x: to.x, y: to.y }
  }

  const scale = Math.min(
    dx === 0 ? Infinity : (to.width / 2 + gap) / Math.abs(dx),
    dy === 0 ? Infinity : (to.height / 2 + gap) / Math.abs(dy)
  )

  return { x: to.x + dx * scale, y: to.y + dy * scale }
}

/** The width of an edge label in the graph font. */
export function edgeLabelWidth(label: string) {
  return Array.from(label).length * EDGE_LABEL_CHARACTER_WIDTH
}

/** How long an arrow between two border points must be to show its label, or to be seen at all. */
function requiredArrowLength(start: Point, end: Point, label = "") {
  const dx = end.x - start.x
  const dy = end.y - start.y
  const length = Math.hypot(dx, dy)

  if (length === 0 || label === "") {
    return MIN_ARROW_LENGTH
  }

  const width = edgeLabelWidth(label)
  const span =
    (Math.abs(dx) / length) * width +
    (Math.abs(dy) / length) * EDGE_LABEL_HEIGHT

  return Math.max(MIN_ARROW_LENGTH, span + EDGE_LABEL_MARGIN)
}

/**
 * The visible part of an arrow from one box to another, which starts at the source border and
 * ends just before the target border.
 */
export function arrowBetween(source: Box, target: Box) {
  return {
    start: borderPoint(target, source, 0),
    end: borderPoint(source, target, ARROW_GAP),
  }
}

/**
 * Whether an edge label fits on the visible part of a line between two points without covering
 * the nodes at its ends.
 */
export function edgeLabelFits(start: Point, end: Point, label: string) {
  const length = Math.hypot(end.x - start.x, end.y - start.y)

  return length > 0 && requiredArrowLength(start, end, label) <= length
}

/** Moves overlapping boxes apart along the axis where they overlap least. */
export function separate(boxes: Box[]) {
  for (let pass = 0; pass < 60; pass++) {
    let moved = false

    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i]
        const b = boxes[j]
        const dx = b.x - a.x
        const dy = b.y - a.y
        const overlapX = (a.width + b.width) / 2 + NODE_GAP - Math.abs(dx)
        const overlapY = (a.height + b.height) / 2 + NODE_GAP / 2 - Math.abs(dy)

        if (overlapX <= 0 || overlapY <= 0) {
          continue
        }

        moved = true

        if (overlapX < overlapY) {
          const shift = (overlapX / 2) * (dx < 0 ? -1 : 1)

          a.x -= shift
          b.x += shift
        } else {
          const shift = (overlapY / 2) * (dy < 0 ? -1 : 1)

          a.y -= shift
          b.y += shift
        }
      }
    }

    if (!moved) {
      return
    }
  }
}
