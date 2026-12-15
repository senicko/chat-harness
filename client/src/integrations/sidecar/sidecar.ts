/**
 * A request the chat engine refused or could not answer.
 * The code is unavailable when the engine could not be reached or did not answer in time.
 */
export class SidecarError extends Error {
  readonly code: string

  constructor(code: string, message: string) {
    super(message)

    this.code = code
  }
}

export interface Sidecar {
  /** Sends a request to the chat engine and resolves its result. Rejects with SidecarError. */
  request<T>(method: string, params?: object): Promise<T>
  /**
   * Streams the events of a subscription to receive and returns the unsubscribe function.
   * Calls failed once when the subscription could not start.
   */
  subscribe<T>(
    params: object,
    receive: (event: T) => void,
    failed: () => void
  ): () => void
  /**
   * Calls the handler when any window changed engine data, with the method that changed it.
   * The method is null when every query may be stale, for example after the engine restarted.
   * Resolves the listener cleanup.
   */
  onChange(handler: (method: string | null) => void): Promise<() => void>
}
