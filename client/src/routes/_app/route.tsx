import { useEffect } from "react"
import { useQueryClient } from "@tanstack/react-query"
import { sidecar } from "@/integrations/sidecar"
import { createFileRoute, Outlet } from "@tanstack/react-router"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { chatsQueryOptions } from "@/features/chats/queries"

import { AppSidebar } from "./-components/app-sidebar"
import { useDesktopMenu } from "./-hooks/use-desktop-menu"

export const Route = createFileRoute("/_app")({
  loader: async ({ context: { queryClient } }) => {
    await queryClient.query(chatsQueryOptions()).catch(() => undefined)
  },
  component: AppLayout,
})

function AppLayout() {
  useDesktopMenu()

  const client = useQueryClient()

  useEffect(() => {
    const subscription = sidecar.onChange(() => {
      void client.invalidateQueries({ queryKey: ["chats"] })
    })

    return () => {
      void subscription.then((stop) => stop())
    }
  }, [client])

  return (
    <SidebarProvider className="h-svh">
      <AppSidebar />
      <SidebarInset className="min-h-0">
        <Outlet />
      </SidebarInset>
    </SidebarProvider>
  )
}
