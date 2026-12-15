import { useEffect, useEffectEvent } from "react"
import { useNavigate } from "@tanstack/react-router"

import { desktop } from "@/integrations/desktop"

import { useIsSending } from "./use-is-sending"

function logError(error: unknown) {
  console.error(error)
}

/** Routes native menu actions to this window and syncs availability on focus. */
export function useDesktopMenu() {
  const navigate = useNavigate()
  const sending = useIsSending()

  const openChat = useEffectEvent(() => {
    if (!sending) {
      void navigate({ to: "/" })
    }
  })

  const openSettings = useEffectEvent(() => {
    if (!sending) {
      void navigate({ to: "/settings" })
    }
  })

  useEffect(() => {
    const subscriptions = [
      desktop.onNewChat(openChat),
      desktop.onSettings(openSettings),
    ]

    for (const subscription of subscriptions) {
      subscription.catch(logError)
    }

    return () => {
      for (const subscription of subscriptions) {
        subscription.then((unlisten) => unlisten()).catch(() => {})
      }
    }
  }, [])

  useEffect(() => {
    function syncMenu() {
      desktop.setNewChatEnabled(!sending).catch(logError)
    }

    syncMenu()

    window.addEventListener("focus", syncMenu)

    return () => window.removeEventListener("focus", syncMenu)
  }, [sending])
}
