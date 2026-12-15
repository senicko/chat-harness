import { useEffect, useEffectEvent } from "react"
import { useNavigate } from "@tanstack/react-router"

import { desktop } from "@/integrations/desktop"

import { useIsSending } from "./use-is-sending"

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
    const subscription = desktop.onNewChat(openChat)

    return () => {
      void subscription.then((unlisten) => unlisten())
    }
  }, [])

  useEffect(() => {
    const subscription = desktop.onSettings(openSettings)

    return () => {
      void subscription.then((unlisten) => unlisten())
    }
  }, [])

  useEffect(() => {
    function syncMenu() {
      void desktop.setNewChatEnabled(!sending)
    }

    syncMenu()

    window.addEventListener("focus", syncMenu)

    return () => window.removeEventListener("focus", syncMenu)
  }, [sending])
}
