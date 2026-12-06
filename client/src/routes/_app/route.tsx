import { createFileRoute, Outlet } from "@tanstack/react-router"

import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { chatsQueryOptions } from "@/features/chats/queries"

import { AppSidebar } from "./-components/app-sidebar"

export const Route = createFileRoute("/_app")({
  loader: ({ context: { queryClient } }) =>
    queryClient.ensureQueryData(chatsQueryOptions()),
  component: AppLayout,
})

function AppLayout() {
  return (
    <SidebarProvider className="h-svh">
      <AppSidebar />
      <SidebarInset className="min-h-0">
        <Outlet />
      </SidebarInset>
    </SidebarProvider>
  )
}
