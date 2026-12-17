/** Whether an event started on a node rather than on the background of the graph. */
export function isNodeTarget(target: EventTarget | null) {
  return (
    target instanceof Element && target.closest("[data-graph-node]") !== null
  )
}
