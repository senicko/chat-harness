import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { PencilIcon, PlusIcon, XIcon } from "lucide-react"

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
import { hideModel, type Selection } from "@/features/inference/api"
import { sourceLabel } from "@/features/inference/models"

import { EndpointDialog } from "./endpoint-dialog"

export function InferenceServers({ servers }: { servers: Selection[] }) {
  const client = useQueryClient()
  const [dialog, setDialog] = useState<{ open: boolean; editing?: Selection }>({
    open: false,
  })

  const hide = useMutation({
    mutationFn: hideModel,
    onSettled: () => invalidateChanged(client, "hideModel"),
  })

  return (
    <>
      <Section>
        <SectionHeader>
          <SectionTitle>External API</SectionTitle>
          <SectionDescription>
            Chat Completions endpoints such as a hosted API.
          </SectionDescription>
        </SectionHeader>
        <SectionContent>
          {servers.map((item) => (
            <SectionItem key={item.revision}>
              <SectionItemText>
                <SectionItemTitle title={item.model}>
                  {item.model}
                </SectionItemTitle>
                <SectionItemDescription title={item.endpoint}>
                  {sourceLabel(item)}
                </SectionItemDescription>
              </SectionItemText>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={"Edit " + item.model}
                title="Edit endpoint"
                onClick={() => setDialog({ open: true, editing: item })}
              >
                <PencilIcon />
              </Button>
              <Button
                size="icon-sm"
                variant="ghost"
                aria-label={"Hide " + item.model}
                title="Remove from picker. Existing chats keep their settings."
                disabled={hide.isPending}
                onClick={() => hide.mutate(item.revision)}
              >
                <XIcon />
              </Button>
            </SectionItem>
          ))}
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="self-center rounded-full px-3"
            onClick={() => setDialog({ open: true })}
          >
            <PlusIcon />
            Add
          </Button>
          <FieldError>{hide.error?.message}</FieldError>
        </SectionContent>
      </Section>
      <EndpointDialog
        open={dialog.open}
        editing={dialog.editing}
        onOpenChange={(open) => setDialog((current) => ({ ...current, open }))}
      />
    </>
  )
}
