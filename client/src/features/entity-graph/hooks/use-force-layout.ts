import { useEffect, useEffectEvent, useState } from "react"

import type { EntityGraphData } from "../utils/entity-graph"
import {
  createSimulation,
  layoutKey,
  simulationBoxes,
} from "../utils/force-layout"
import type { Box } from "../utils/graph-geometry"

/** Steps run before the first frame, so the animation starts from a loose arrangement. */
const WARM_UP_STEPS = 20

/**
 * Animates a spring layout of a graph and returns where every node is now. Calls onSettle once
 * the layout comes to rest. The layout restarts only when the nodes or arrows of the graph change.
 */
export function useForceLayout(
  graph: EntityGraphData,
  onSettle?: (boxes: Map<string, Box>) => void
) {
  const [boxes, setBoxes] = useState(() => new Map<string, Box>())

  const key = layoutKey(graph)

  const settled = useEffectEvent((boxes: Map<string, Box>) => onSettle?.(boxes))

  const start = useEffectEvent(() =>
    createSimulation(graph).tick(WARM_UP_STEPS)
  )

  useEffect(() => {
    const simulation = start()

    simulation
      .on("tick", () => setBoxes(simulationBoxes(simulation)))
      .on("end", () => settled(simulationBoxes(simulation)))
      .restart()

    return () => {
      simulation.stop()
    }
  }, [key])

  return boxes
}
