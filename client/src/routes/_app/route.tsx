import { createFileRoute, Outlet } from "@tanstack/react-router"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { chatsQueryOptions } from "@/features/chats/queries"

import { AppSidebar } from "./-components/app-sidebar"
import { useDesktopMenu } from "./-hooks/use-desktop-menu"

export const Route = createFileRoute("/_app")({
  loader: ({ context: { queryClient } }) =>
    queryClient.prefetchQuery(chatsQueryOptions()),
  component: AppLayout,
})

function AppLayout() {
  useDesktopMenu()

  return (
    <SidebarProvider className="h-svh">
      <AppSidebar />
      <SidebarInset className="min-h-0">
        <Outlet />
      </SidebarInset>
    </SidebarProvider>
  )
}
