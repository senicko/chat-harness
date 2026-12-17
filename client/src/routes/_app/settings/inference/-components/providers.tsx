import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { PencilIcon, PlusIcon, Trash2Icon } from "lucide-react"

import { ConfirmDialog } from "@/components/confirm-dialog"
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
import { FieldError } from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import {
  removeConnection,
  type Connection,
  type LibraryItem,
} from "@/features/inference/api"
import { PROVIDER_NAMES, sourceLabel } from "@/features/inference/models"
import { connectionsQueryOptions } from "@/features/inference/queries"
import { formatCount } from "@/lib/format-text"

import { ConnectionDialog } from "./connection-dialog"

/** Connected providers, each edited in a dialog with its key and model IDs. */
export function Providers({ models }: { models: LibraryItem[] }) {
  const client = useQueryClient()
  const connections = useQuery(connectionsQueryOptions())
  const [dialog, setDialog] = useState<{ open: boolean; editing?: Connection }>(
    { open: false }
  )
  const [removing, setRemoving] = useState<Connection>()

  const remove = useMutation({
    mutationFn: removeConnection,
    onSettled: () => invalidateChanged(client, "removeConnection"),
  })

  const saved = connections.data ?? []

  return (
    <>
      <Section>
        <SectionHeader>
          <SectionTitle>Providers</SectionTitle>
          <SectionDescription>
            OpenAI, Claude and servers with a Chat Completions API. Edit one to
            change its key or model IDs.
          </SectionDescription>
        </SectionHeader>
        <SectionContent>
          {saved.map((connection) => (
            <Provider
              key={connection.id}
              connection={connection}
              count={
                models.filter((item) => item.connectionId === connection.id)
                  .length
              }
              onEdit={() => setDialog({ open: true, editing: connection })}
              onRemove={() => setRemoving(connection)}
            />
          ))}
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="self-center rounded-full px-3"
            onClick={() => setDialog({ open: true })}
          >
            <PlusIcon />
            Connect a provider
          </Button>
          <FieldError>
            {(connections.error ?? remove.error)?.message}
          </FieldError>
        </SectionContent>
      </Section>
      <ConnectionDialog
        open={dialog.open}
        editing={dialog.editing}
        connected={saved.map((connection) => connection.provider)}
        onOpenChange={(open) => setDialog((current) => ({ ...current, open }))}
        onConnected={(connection) =>
          setDialog({ open: true, editing: connection })
        }
      />
      <ConfirmDialog
        open={!!removing}
        title={<>Disconnect {removing && providerName(removing)}?</>}
        description="Its models leave the model picker. Chats that use them keep them."
        confirmLabel="Disconnect"
        destructive
        onConfirm={() => {
          if (removing) {
            remove.mutate(removing.id)

            setRemoving(undefined)
          }
        }}
        onDismiss={() => setRemoving(undefined)}
      />
    </>
  )
}

/** The provider name for hosted providers, or the server host. */
function providerName(connection: Connection) {
  return connection.provider === "custom"
    ? sourceLabel(connection)
    : PROVIDER_NAMES[connection.provider]
}

interface ProviderProps {
  connection: Connection
  count: number
  onEdit: () => void
  onRemove: () => void
}

function Provider({ connection, count, onEdit, onRemove }: ProviderProps) {
  const name = providerName(connection)

  return (
    <SectionItem>
      <SectionItemText>
        <SectionItemTitle>{name}</SectionItemTitle>
        <SectionItemDescription>
          {formatCount(count, "model")}
        </SectionItemDescription>
      </SectionItemText>
      <Button
        size="icon-sm"
        variant="ghost"
        aria-label={"Edit " + name}
        title="Edit key and models"
        onClick={onEdit}
      >
        <PencilIcon />
      </Button>
      <Button
        size="icon-sm"
        variant="ghost"
        aria-label={"Disconnect " + name}
        title="Disconnect"
        onClick={onRemove}
      >
        <Trash2Icon />
      </Button>
    </SectionItem>
  )
}
