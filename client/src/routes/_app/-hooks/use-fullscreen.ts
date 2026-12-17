import { useEffect, useState } from "react"

import { desktop } from "@/integrations/desktop"

/** Whether this window is in full screen. */
export function useFullscreen() {
  const [fullscreen, setFullscreen] = useState(false)

  useEffect(() => {
    const subscription = desktop.onFullscreenChange(setFullscreen)

    subscription.catch(console.error)

    return () => {
      subscription.then((unlisten) => unlisten()).catch(() => {})
    }
  }, [])

  return fullscreen
}
