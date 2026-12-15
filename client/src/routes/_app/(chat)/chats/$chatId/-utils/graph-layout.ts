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

export interface LayoutNode {
  id: string
  size: Size
  /** Focus nodes are kept near the center. */
  focus: boolean
}

export interface LayoutEdge {
  source: string
  target: string
  /** Text drawn along the arrow, which the arrow is made long enough to hold. */
  label?: string
}

const NODE_HEIGHT = 24

const CHARACTER_WIDTH = 6.6
const NODE_PADDING = 10
const SPACING = 40
const GAP = 10
const ITERATIONS = 300

/** Nodes farther apart than this stop pushing each other away. */
const REPULSION_RANGE = SPACING * 4

/** Vertical pull relative to horizontal, so the graph spreads wider than it is tall. */
const FLATTENING = 3.5

const EDGE_LABEL_CHARACTER_WIDTH = 5.5
const EDGE_LABEL_HEIGHT = 12
const EDGE_LABEL_MARGIN = 8

/** The shortest visible arrow between two node borders. */
const MIN_ARROW_LENGTH = 28

/** The gap that the arrow head leaves before its target. */
const ARROW_GAP = 3

/** The size of a node that shows a label in the graph font. */
export function nodeSize(label: string): Size {
  return {
    width: Array.from(label).length * CHARACTER_WIDTH + NODE_PADDING * 2,
    height: NODE_HEIGHT,
  }
}

function initialPositions(nodes: LayoutNode[]) {
  const focusCount = nodes.filter((node) => node.focus).length
  let focusIndex = 0
  let otherIndex = 0

  return nodes.map((node) => {
    if (node.focus) {
      const angle = (focusIndex++ * 2 * Math.PI) / focusCount
      const radius = focusCount > 1 ? SPACING : 0

      return { x: Math.cos(angle) * radius, y: Math.sin(angle) * radius }
    }

    const index = otherIndex++
    const angle = index * 2.399963
    const radius = SPACING * 1.5 + 30 * Math.sqrt(index)

    return { x: Math.cos(angle) * radius, y: Math.sin(angle) * radius }
  })
}

/** Moves overlapping boxes apart along the axis where they overlap least. */
function separate(boxes: Box[]) {
  for (let pass = 0; pass < 60; pass++) {
    let moved = false

    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i]
        const b = boxes[j]
        const dx = b.x - a.x
        const dy = b.y - a.y
        const overlapX = (a.width + b.width) / 2 + GAP - Math.abs(dx)
        const overlapY = (a.height + b.height) / 2 + GAP / 2 - Math.abs(dy)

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

/**
 * Places nodes with a force simulation and then removes overlaps. The same input always gives
 * the same layout, centered near the origin.
 */
export function layoutGraph(
  nodes: LayoutNode[],
  edges: LayoutEdge[]
): Map<string, Box> {
  const positions = initialPositions(nodes)
  const index = new Map(nodes.map((node, position) => [node.id, position]))
  const links = edges.flatMap((edge) => {
    const source = index.get(edge.source)
    const target = index.get(edge.target)

    return source === undefined || target === undefined
      ? []
      : [[source, target]]
  })

  for (let step = 0; step < ITERATIONS; step++) {
    const limit = 30 * (1 - step / ITERATIONS) + 0.5
    const shifts = positions.map(() => ({ x: 0, y: 0 }))

    for (let i = 0; i < positions.length; i++) {
      for (let j = i + 1; j < positions.length; j++) {
        const dx = positions[j].x - positions[i].x || 0.01
        const dy = positions[j].y - positions[i].y
        const distance = Math.max(Math.hypot(dx, dy), 1)

        if (distance > REPULSION_RANGE) {
          continue
        }

        const force = (SPACING * SPACING) / distance

        shifts[i].x -= (dx / distance) * force
        shifts[i].y -= (dy / distance) * force
        shifts[j].x += (dx / distance) * force
        shifts[j].y += (dy / distance) * force
      }
    }

    for (const [i, j] of links) {
      const dx = positions[j].x - positions[i].x
      const dy = positions[j].y - positions[i].y
      const distance = Math.max(Math.hypot(dx, dy), 1)
      const ideal = SPACING + (nodes[i].size.width + nodes[j].size.width) / 3
      const force = (distance - ideal) * 0.5

      shifts[i].x += (dx / distance) * force
      shifts[i].y += (dy / distance) * force
      shifts[j].x -= (dx / distance) * force
      shifts[j].y -= (dy / distance) * force
    }

    positions.forEach((position, i) => {
      const pull = nodes[i].focus ? 0.3 : 0.12

      shifts[i].x -= position.x * pull
      shifts[i].y -= position.y * pull * FLATTENING

      const length = Math.hypot(shifts[i].x, shifts[i].y)
      const scale = length > limit ? limit / length : 1

      position.x += shifts[i].x * scale
      position.y += shifts[i].y * scale
    })
  }

  const boxes = nodes.map((node, i) => ({ ...positions[i], ...node.size }))
  const degrees = nodes.map(() => 0)

  for (const [i, j] of links) {
    degrees[i]++
    degrees[j]++
  }

  separate(boxes)

  for (let round = 0; round < 4; round++) {
    const lengthened = lengthen(boxes, links, edges, degrees)

    separate(boxes)

    if (!lengthened) {
      break
    }
  }

  return new Map(nodes.map((node, i) => [node.id, boxes[i]]))
}

/**
 * Moves the less connected end of every arrow that is shorter than its label needs away from the
 * other end. Returns whether anything moved.
 */
function lengthen(
  boxes: Box[],
  links: number[][],
  edges: LayoutEdge[],
  degrees: number[]
) {
  let moved = false

  for (let pass = 0; pass < 20; pass++) {
    let changed = false

    links.forEach(([i, j], link) => {
      const start = borderPoint(boxes[j], boxes[i], 0)
      const end = borderPoint(boxes[i], boxes[j], ARROW_GAP)
      const deficit =
        requiredArrowLength(start, end, edges[link].label) -
        Math.hypot(end.x - start.x, end.y - start.y)

      if (deficit <= 0.5) {
        return
      }

      const [anchor, moving] = degrees[j] <= degrees[i] ? [i, j] : [j, i]
      const dx = boxes[moving].x - boxes[anchor].x || 0.01
      const dy = boxes[moving].y - boxes[anchor].y
      const distance = Math.hypot(dx, dy)

      boxes[moving].x += (dx / distance) * deficit
      boxes[moving].y += (dy / distance) * deficit
      changed = true
    })

    if (!changed) {
      break
    }

    moved = true
  }

  return moved
}

/** The smallest rectangle around the boxes, as its top left corner and size. */
export function bounds(boxes: Iterable<Box>) {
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

/** How long an arrow between two border points must be to show its label, or to be seen at all. */
function requiredArrowLength(start: Point, end: Point, label = "") {
  const dx = end.x - start.x
  const dy = end.y - start.y
  const length = Math.hypot(dx, dy)

  if (length === 0 || label === "") {
    return MIN_ARROW_LENGTH
  }

  const width = Array.from(label).length * EDGE_LABEL_CHARACTER_WIDTH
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
