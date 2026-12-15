import { Channel, invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

export class SidecarError extends Error {
  readonly code: string

  constructor(code: string, message: string) {
    super(message)

    this.code = code
  }
}

interface Sidecar {
  request<T>(method: string, params?: object): Promise<T>
  subscribe<T>(
    params: object,
    receive: (event: T) => void,
    failed: () => void
  ): () => void
  onChange(handler: () => void): Promise<() => void>
}

export const sidecar: Sidecar = {
  async request(method, params = {}) {
    try {
      return await invoke("chat_request", { method, params, events: null })
    } catch (error) {
      if (
        error &&
        typeof error === "object" &&
        "code" in error &&
        "message" in error
      ) {
        throw new SidecarError(String(error.code), String(error.message))
      }

      throw new Error(String(error), { cause: error })
    }
  },
  subscribe<T>(
    params: object,
    receive: (event: T) => void,
    failed: () => void
  ) {
    const subscriptionId = crypto.randomUUID()

    let closed = false
    const events = new Channel<T>()

    events.onmessage = (event) => {
      if (!closed) {
        receive(event)
      }
    }

    const ready = invoke("chat_request", {
      method: "subscribe",
      params: { ...params, subscriptionId },
      events,
    })

    void ready.catch(() => {
      if (!closed) {
        failed()
      }
    })

    return () => {
      closed = true

      void ready
        .then(() => sidecar.request("unsubscribe", { subscriptionId }))
        .catch(() => {})
    }
  },
  onChange: (handler) => listen("chat-changed", handler),
}
