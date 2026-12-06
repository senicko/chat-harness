import { useSuspenseQuery } from "@tanstack/react-query"
import { Link, useParams } from "@tanstack/react-router"
import { SquarePenIcon } from "lucide-react"

import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from "@/components/ui/sidebar"
import { chatsQueryOptions } from "@/features/chats/queries"
import { cn } from "@/lib/utils"

export function AppSidebar() {
  const { data: chats } = useSuspenseQuery(chatsQueryOptions())
  const { chatId: activeChatId } = useParams({ strict: false })
  const { setOpenMobile } = useSidebar()

  const closeMobile = () => setOpenMobile(false)

  return (
    <Sidebar>
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton render={<Link to="/" onClick={closeMobile} />}>
              <SquarePenIcon />
              <span>New chat</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>Chats</SidebarGroupLabel>
          <SidebarGroupContent>
            {chats.length === 0 ? (
              <p className="px-2 text-sm text-muted-foreground">No chats yet</p>
            ) : (
              <SidebarMenu className="gap-1">
                {chats.map((chat) => (
                  <SidebarMenuItem key={chat.id}>
                    <SidebarMenuButton
                      isActive={chat.id === activeChatId}
                      className={cn(chat.generating && "pr-8")}
                      render={
                        <Link
                          to="/chats/$chatId"
                          params={{ chatId: chat.id }}
                          onClick={closeMobile}
                        />
                      }
                    >
                      <span className="truncate">{chat.title}</span>
                      {chat.generating && (
                        <span className="sr-only">(generating)</span>
                      )}
                    </SidebarMenuButton>
                    {chat.generating && (
                      <SidebarMenuBadge>
                        <GeneratingDot />
                      </SidebarMenuBadge>
                    )}
                  </SidebarMenuItem>
                ))}
              </SidebarMenu>
            )}
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
    </Sidebar>
  )
}

function GeneratingDot() {
  return (
    <span aria-hidden className="relative flex size-2">
      <span className="absolute inline-flex size-full animate-ping rounded-full bg-primary opacity-75" />
      <span className="relative inline-flex size-2 rounded-full bg-primary" />
    </span>
  )
}
