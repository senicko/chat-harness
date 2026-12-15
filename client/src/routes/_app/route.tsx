import { useEffect, type CSSProperties } from "react"
import { useQueryClient } from "@tanstack/react-query"
import { createFileRoute, Outlet } from "@tanstack/react-router"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { changedQueryKeys } from "@/features/chats/changes"
import { chatsQueryOptions } from "@/features/chats/queries"
import { sidecar } from "@/integrations/sidecar"
import { cn } from "@/lib/utils"

import { AppSidebar } from "./-components/app-sidebar"
import { SidebarResizeHandle } from "./-components/sidebar-resize-handle"
import { useDesktopMenu } from "./-hooks/use-desktop-menu"
import { useSidebarWidth } from "./-hooks/use-sidebar-width"

export const Route = createFileRoute("/_app")({
  loader: async ({ context: { queryClient } }) => {
    await queryClient
      .query({ ...chatsQueryOptions(), staleTime: "static" })
      .catch(() => undefined)
  },
  component: AppLayout,
})

function AppLayout() {
  useDesktopMenu()

  const client = useQueryClient()
  const sidebarWidth = useSidebarWidth()

  useEffect(() => {
    const subscription = sidecar.onChange((method) => {
      for (const queryKey of changedQueryKeys(method)) {
        void client.invalidateQueries({ queryKey })
      }
    })

    subscription.catch((error: unknown) => console.error(error))

    return () => {
      subscription.then((stop) => stop()).catch(() => {})
    }
  }, [client])

  return (
    <SidebarProvider
      style={{ "--sidebar-width": `${sidebarWidth.width}px` } as CSSProperties}
      className={cn(
        "h-svh",
        sidebarWidth.resizing &&
          "cursor-col-resize select-none **:data-[slot=sidebar-container]:transition-none **:data-[slot=sidebar-gap]:transition-none"
      )}
    >
      <AppSidebar />
      <SidebarResizeHandle {...sidebarWidth} />
      <SidebarInset className="min-h-0 min-w-0 has-data-[slot=pdf-viewer]:bg-transparent">
        <Outlet />
      </SidebarInset>
    </SidebarProvider>
  )
}
