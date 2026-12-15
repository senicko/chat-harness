import { useQuery } from "@tanstack/react-query"
import { Link, useMatchRoute, useParams } from "@tanstack/react-router"
import {
  ArchiveIcon,
  CircleAlertIcon,
  EllipsisIcon,
  SquarePenIcon,
  SettingsIcon,
} from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarFooter,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
  useSidebar,
} from "@/components/ui/sidebar"
import type { Chat } from "@/features/chats/api"
import { chatsQueryOptions } from "@/features/chats/queries"
import { cn } from "@/lib/utils"

import { useArchiveChat } from "../-hooks/use-archive-chat"
import { useIsSending } from "../-hooks/use-is-sending"

export function AppSidebar() {
  const { setOpenMobile } = useSidebar()
  const sending = useIsSending()
  const matchRoute = useMatchRoute()

  const closeMobile = () => setOpenMobile(false)

  return (
    <Sidebar>
      <SidebarHeader
        data-tauri-drag-region
        className="h-12 flex-row items-center justify-end pl-19"
      >
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="New chat"
          title="New chat"
          aria-disabled={sending}
          tabIndex={sending ? -1 : undefined}
          nativeButton={false}
          render={<Link to="/" onClick={closeMobile} />}
          className="aria-disabled:pointer-events-none aria-disabled:opacity-50"
        >
          <SquarePenIcon />
        </Button>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>Chats</SidebarGroupLabel>
          <SidebarGroupContent>
            <ChatList disabled={sending} onNavigate={closeMobile} />
          </SidebarGroupContent>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <SidebarMenuButton
          isActive={!!matchRoute({ to: "/settings", fuzzy: true })}
          aria-disabled={sending}
          tabIndex={sending ? -1 : undefined}
          render={<Link to="/settings" onClick={closeMobile} />}
          className="text-sidebar-foreground/80 hover:bg-sidebar-accent/50 hover:text-sidebar-foreground aria-disabled:pointer-events-none aria-disabled:opacity-50 dark:hover:bg-background/50 data-active:text-sidebar-foreground data-active:hover:bg-sidebar-accent dark:data-active:bg-background dark:data-active:hover:bg-background"
        >
          <SettingsIcon />
          <span>Settings</span>
        </SidebarMenuButton>
      </SidebarFooter>
    </Sidebar>
  )
}

interface ChatListProps {
  disabled: boolean
  onNavigate: () => void
}

function ChatList({ disabled, onNavigate }: ChatListProps) {
  const {
    data: chats,
    error,
    refetch,
    isFetching,
  } = useQuery(chatsQueryOptions())
  const { chatId: activeChatId } = useParams({ strict: false })

  if (chats === undefined) {
    return error ? (
      <div role="alert" className="flex flex-col items-start gap-2 px-2">
        <p className="flex items-center gap-2 text-sm text-destructive">
          <CircleAlertIcon className="size-4 shrink-0" />
          The chats could not be loaded.
        </p>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void refetch()}
          disabled={isFetching}
        >
          Retry
        </Button>
      </div>
    ) : (
      <SidebarMenu className="gap-1">
        {Array.from({ length: 3 }, (_, index) => (
          <SidebarMenuItem key={index}>
            <SidebarMenuSkeleton />
          </SidebarMenuItem>
        ))}
      </SidebarMenu>
    )
  }

  if (chats.length === 0) {
    return <p className="px-2 text-sm text-muted-foreground">No chats yet</p>
  }

  return (
    <SidebarMenu className="gap-1">
      {chats.map((chat) => (
        <ChatItem
          key={chat.id}
          chat={chat}
          active={chat.id === activeChatId}
          disabled={disabled}
          onNavigate={onNavigate}
        />
      ))}
    </SidebarMenu>
  )
}

interface ChatItemProps {
  chat: Chat
  active: boolean
  disabled: boolean
  onNavigate: () => void
}

function ChatItem({ chat, active, disabled, onNavigate }: ChatItemProps) {
  const archive = useArchiveChat()

  return (
    <SidebarMenuItem>
      <SidebarMenuButton
        isActive={active}
        aria-disabled={disabled}
        tabIndex={disabled ? -1 : undefined}
        className={cn(
          "group-focus-within/menu-item:pr-8 group-hover/menu-item:pr-8",
          "group-hover/menu-item:bg-sidebar-accent/50 group-hover/menu-item:text-sidebar-accent-foreground group-has-data-popup-open/menu-item:bg-sidebar-accent/50 hover:bg-sidebar-accent/50",
          "dark:group-hover/menu-item:bg-background/50 dark:group-has-data-popup-open/menu-item:bg-background/50 dark:hover:bg-background/50",
          "data-active:group-hover/menu-item:bg-sidebar-accent data-active:hover:bg-sidebar-accent dark:data-active:bg-background dark:data-active:group-hover/menu-item:bg-background dark:data-active:hover:bg-background",
          chat.generating && "pr-8"
        )}
        render={
          <Link
            to="/chats/$chatId"
            params={{ chatId: chat.id }}
            onClick={onNavigate}
          />
        }
      >
        <span className="truncate">{chat.title}</span>
        {chat.generating && <span className="sr-only">(generating)</span>}
      </SidebarMenuButton>
      {chat.generating && (
        <SidebarMenuBadge className="group-focus-within/menu-item:opacity-0 group-hover/menu-item:opacity-0">
          <GeneratingDot />
        </SidebarMenuBadge>
      )}
      {!disabled && (
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuAction
                showOnHover
                aria-label={`More actions for ${chat.title}`}
                title="More"
                className="data-popup-open:opacity-100"
              />
            }
          >
            <EllipsisIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent side="bottom" align="start" className="w-auto">
            <DropdownMenuItem
              disabled={archive.isPending}
              onClick={() => archive.mutate(chat.id)}
            >
              <ArchiveIcon />
              Archive
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      )}
    </SidebarMenuItem>
  )
}

function GeneratingDot() {
  return (
    <span aria-hidden className="relative flex size-2">
      <span className="absolute inline-flex size-full animate-ping rounded-full bg-current opacity-75" />
      <span className="relative inline-flex size-2 rounded-full bg-current" />
    </span>
  )
}
