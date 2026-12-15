import type { IndexState } from "@/features/attachments/api"

export interface IndexStatus {
  label: string
  /** Counted progress, when the step reports it. */
  progress?: { done: number; total: number }
  failed?: boolean
}

/** Describes an index that is running or failed, or returns undefined when there is nothing to report. */
export function indexStatus(index: IndexState): IndexStatus | undefined {
  switch (index.state) {
    case "none":
    case "ready": {
      return undefined
    }
    case "queued": {
      return { label: "Waiting to embed" }
    }
    case "downloading": {
      return {
        label: "Downloading search model",
        progress: { done: index.received, total: index.total },
      }
    }
    case "reading": {
      return { label: "Reading text" }
    }
    case "embedding": {
      return {
        label: "Embedding",
        progress: { done: index.done, total: index.total },
      }
    }
    case "extracting": {
      return {
        label: "Reading facts",
        progress: { done: index.done, total: index.total },
      }
    }
    case "failed": {
      return { label: index.message, failed: true }
    }
  }
}
