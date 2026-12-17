import { useState, type KeyboardEvent } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { XIcon } from "lucide-react"

import {
  SectionItem,
  SectionItemText,
  SectionItemTitle,
} from "@/components/section"
import { Button } from "@/components/ui/button"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { invalidateChanged } from "@/features/chats/changes"
import { addModel, hideModel } from "@/features/inference/api"
import { modelsQueryOptions } from "@/features/inference/queries"

/** The model IDs of a connection, which change as soon as they are added or removed. */
export function ProviderModels({ connectionId }: { connectionId: string }) {
  const client = useQueryClient()
  const library = useQuery(modelsQueryOptions())
  const [model, setModel] = useState("")

  const add = useMutation({
    mutationFn: (id: string) => addModel(connectionId, id),
    onSuccess: () => setModel(""),
    onSettled: () => invalidateChanged(client, "addModel"),
  })

  const hide = useMutation({
    mutationFn: hideModel,
    onSettled: () => invalidateChanged(client, "hideModel"),
  })

  const models =
    library.data?.filter((item) => item.connectionId === connectionId) ?? []

  function submit() {
    if (model.trim() && !add.isPending) {
      add.mutate(model)
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault()

      submit()
    }
  }

  return (
    <Field>
      <FieldLabel htmlFor="model-id">Models</FieldLabel>
      <div className="flex gap-2">
        <Input
          id="model-id"
          placeholder="Add a model ID"
          spellCheck={false}
          autoComplete="off"
          maxLength={512}
          value={model}
          disabled={add.isPending}
          onKeyDown={onKeyDown}
          onChange={(event) => {
            setModel(event.target.value)

            if (add.isError) {
              add.reset()
            }
          }}
        />
        <Button
          type="button"
          variant="outline"
          disabled={!model.trim() || add.isPending}
          onClick={submit}
        >
          Add
        </Button>
      </div>
      <FieldError>
        {(library.error ?? add.error ?? hide.error)?.message}
      </FieldError>
      {models.length > 0 && (
        <div className="list-scroller edge-fade flex max-h-64 flex-col gap-4 overflow-y-auto">
          {models.map((item) => (
            <SectionItem key={item.revision}>
              <SectionItemText>
                <SectionItemTitle title={item.model}>
                  {item.model}
                </SectionItemTitle>
              </SectionItemText>
              <Button
                type="button"
                size="icon-sm"
                variant="ghost"
                aria-label={"Remove " + item.model}
                title="Remove"
                disabled={hide.isPending}
                onClick={() => hide.mutate(item.revision)}
              >
                <XIcon />
              </Button>
            </SectionItem>
          ))}
        </div>
      )}
      <FieldDescription>
        Added and removed models apply right away. Chats that use a removed
        model keep it.
      </FieldDescription>
    </Field>
  )
}
