import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { ArchiveRestoreIcon, CircleAlertIcon, Trash2Icon } from "lucide-react"

import {
  Section,
  SectionContent,
  SectionDescription,
  SectionHeader,
  SectionItem,
  SectionItemDescription,
  SectionItemText,
  SectionItemTitle,
  SectionTitle,
} from "@/components/section"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import {
  deleteChat,
  restoreChat,
  type ArchivedChat,
  type ChatId,
} from "@/features/chats/api"
import { invalidateChanged } from "@/features/chats/changes"
import { archivedChatsQueryOptions } from "@/features/chats/queries"
import { formatEpochDate } from "@/lib/format-date"

import { SettingsPage } from "../-components/settings-page"
import { DeleteChatDialog } from "./-components/delete-chat-dialog"

export const Route = createFileRoute("/_app/settings/archive")({
  component: ArchiveSettings,
})

function ArchiveSettings() {
  const queryClient = useQueryClient()
  const archived = useQuery(archivedChatsQueryOptions())
  const [pendingDelete, setPendingDelete] = useState<ArchivedChat>()

  const restore = useMutation({
    mutationFn: (chatId: ChatId) => restoreChat(chatId),
    onSettled: () => invalidateChanged(queryClient, "restoreChat"),
  })

  const remove = useMutation({
    mutationFn: (chatId: ChatId) => deleteChat(chatId),
    onSuccess: () => setPendingDelete(undefined),
    onSettled: () => invalidateChanged(queryClient, "deleteChat"),
  })

  const busy = restore.isPending || remove.isPending
  const error = restore.error ?? remove.error

  return (
    <SettingsPage title="Archive">
      <Section>
        <SectionHeader>
          <SectionTitle>Archived chats</SectionTitle>
          <SectionDescription>
            Archived chats are hidden from the sidebar. Restore one to bring it
            back, or delete it for good.
          </SectionDescription>
        </SectionHeader>
        <SectionContent>
          {archived.isPending && (
            <div className="flex items-center gap-2 text-sm text-muted-foreground">
              <Spinner aria-hidden />
              Loading archived chats
            </div>
          )}
          {archived.isError && (
            <p role="alert" className="text-sm text-destructive">
              The archived chats could not be loaded.
            </p>
          )}
          {archived.data?.length === 0 && (
            <p className="text-sm text-muted-foreground">No archived chats</p>
          )}
          {archived.data?.map((chat) => (
            <SectionItem key={chat.id}>
              <SectionItemText>
                <SectionItemTitle>{chat.title}</SectionItemTitle>
                <SectionItemDescription>
                  Archived {formatEpochDate(chat.archivedAt)}
                </SectionItemDescription>
              </SectionItemText>
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => restore.mutate(chat.id)}
              >
                <ArchiveRestoreIcon />
                Restore
              </Button>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Delete ${chat.title}`}
                title="Delete"
                disabled={busy}
                onClick={() => {
                  remove.reset()

                  setPendingDelete(chat)
                }}
                className="text-muted-foreground hover:text-destructive"
              >
                <Trash2Icon />
              </Button>
            </SectionItem>
          ))}
          {error && !pendingDelete && (
            <p
              role="alert"
              className="flex items-center gap-2 text-sm text-destructive"
            >
              <CircleAlertIcon className="size-4 shrink-0" />
              {error.message}
            </p>
          )}
        </SectionContent>
      </Section>
      <DeleteChatDialog
        chat={pendingDelete}
        busy={remove.isPending}
        error={remove.error}
        onConfirm={(chat) => remove.mutate(chat.id)}
        onDismiss={() => setPendingDelete(undefined)}
      />
    </SettingsPage>
  )
}
