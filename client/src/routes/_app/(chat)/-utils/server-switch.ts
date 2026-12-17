import type { Selection } from "@/features/inference/api"

/** Whether an existing chat must confirm a model change because the new model runs on another server. */
export function needsServerConfirm(
  existing: boolean | undefined,
  item: Selection,
  current: Selection
): boolean {
  return !!existing && !!item.endpoint && item.endpoint !== current.endpoint
}
