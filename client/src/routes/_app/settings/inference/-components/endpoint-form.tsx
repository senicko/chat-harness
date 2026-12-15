import { useRef, useState, type FormEvent } from "react"
import { useQuery, useQueryClient, useMutation } from "@tanstack/react-query"

import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import {
  Field,
  FieldGroup,
  FieldError,
  FieldLabel,
  FieldDescription,
} from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import {
  addEndpoint,
  updateEndpoint,
  type Selection,
} from "@/features/inference/api"
import { pickable } from "@/features/inference/models"
import { inferenceKeys, modelsQueryOptions } from "@/features/inference/queries"

interface EndpointFormProps {
  editing?: Selection
  onDone: () => void
}

/** Adds an endpoint to the library, or replaces the edited entry. */
export function EndpointForm({ editing, onDone }: EndpointFormProps) {
  const client = useQueryClient()
  const models = useQuery(modelsQueryOptions())
  const keyInput = useRef<HTMLInputElement>(null)
  const [endpoint, setEndpoint] = useState(editing?.endpoint ?? "")
  const [model, setModel] = useState(editing?.model ?? "")

  const keepsKey = editing?.hasKey && endpoint === editing.endpoint

  const [makeDefault, setMakeDefault] = useState(
    pickable(models.data).length === 0
  )

  const save = useMutation({
    mutationKey: inferenceKeys.saveEndpoint,
    mutationFn: () => {
      const key = keyInput.current?.value.trim() || undefined

      return editing
        ? updateEndpoint({
            revision: editing.revision,
            provider: "custom",
            endpoint,
            model,
            key,
          })
        : addEndpoint({
            provider: "custom",
            endpoint,
            model,
            key,
            makeDefault,
          })
    },
    onSuccess: async () => {
      await invalidateChanged(
        client,
        editing ? "updateEndpoint" : "addEndpoint"
      )

      onDone()
    },
  })

  function clearError() {
    if (save.isError) {
      save.reset()
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault()

    if (!save.isPending) {
      save.mutate()
    }
  }

  return (
    <form className="grid gap-5" onSubmit={submit} onInput={clearError}>
      <fieldset disabled={save.isPending}>
        <FieldGroup className="gap-4">
          <Field>
            <FieldLabel htmlFor="endpoint">Endpoint</FieldLabel>
            <Input
              id="endpoint"
              type="url"
              required
              spellCheck={false}
              value={endpoint}
              onChange={(event) => {
                setEndpoint(event.target.value)

                if (keyInput.current) {
                  keyInput.current.value = ""
                }
              }}
              placeholder="https://example.org/v1/chat/completions"
            />
            <FieldDescription>Use HTTPS for remote servers.</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="model">Model ID</FieldLabel>
            <Input
              id="model"
              required
              maxLength={512}
              spellCheck={false}
              value={model}
              onChange={(event) => setModel(event.target.value)}
              placeholder="Model name on the server"
            />
          </Field>
          <Field>
            <FieldLabel htmlFor="api-key">
              API key{" "}
              <span className="font-normal text-muted-foreground">
                Optional
              </span>
            </FieldLabel>
            <Input
              id="api-key"
              ref={keyInput}
              type="password"
              autoComplete="new-password"
              placeholder={
                keepsKey ? "Leave blank to keep the saved key" : "sk-…"
              }
            />
            <FieldDescription>
              {editing?.hasKey && !keepsKey
                ? "Enter the key again to use it with the new URL."
                : "Only for servers that require one, such as a hosted API. Saved securely in your Mac’s Keychain."}
            </FieldDescription>
          </Field>
          {!editing && (
            <Field orientation="horizontal">
              <Checkbox
                id="make-default"
                disabled={save.isPending}
                checked={makeDefault}
                onCheckedChange={setMakeDefault}
              />
              <FieldLabel htmlFor="make-default">Use for new chats</FieldLabel>
            </Field>
          )}
          {editing && endpoint !== editing.endpoint && (
            <FieldDescription>
              Chats that use the current URL keep it until you switch them.
            </FieldDescription>
          )}
          <FieldError>{save.error?.message}</FieldError>
        </FieldGroup>
      </fieldset>
      <div className="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          disabled={save.isPending}
          onClick={onDone}
        >
          Cancel
        </Button>
        <Button type="submit" disabled={save.isPending}>
          {save.isPending ? "Saving…" : editing ? "Save" : "Add"}
        </Button>
      </div>
    </form>
  )
}
