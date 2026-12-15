import { Channel, invoke } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

import { SidecarError, type Sidecar } from "./sidecar"

function sidecarError(error: unknown) {
  if (
    error &&
    typeof error === "object" &&
    "code" in error &&
    "message" in error
  ) {
    return new SidecarError(String(error.code), String(error.message))
  }

  return new SidecarError("unavailable", String(error))
}

export const tauriSidecar: Sidecar = {
  async request(method, params = {}) {
    try {
      return await invoke("chat_request", { method, params, events: null })
    } catch (error) {
      throw sidecarError(error)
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

    ready.catch(() => {
      if (!closed) {
        failed()
      }
    })

    return () => {
      closed = true

      ready
        .then(() => tauriSidecar.request("unsubscribe", { subscriptionId }))
        .catch(() => {})
    }
  },
  onChange: (handler) =>
    listen<string | null>("chat-changed", (event) => handler(event.payload)),
}
