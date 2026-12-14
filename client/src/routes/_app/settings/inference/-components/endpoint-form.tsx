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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  addEndpoint,
  libraryOptions,
  updateEndpoint,
  type Selection,
} from "@/features/chats/inference"

const presets = {
  dmr: {
    label: "Docker Model Runner",
    endpoint: "http://localhost:12434/engines/v1/chat/completions",
    model: "ai/gemma4:26b-a4b-qat",
  },
  custom: { label: "Custom Chat Completions", endpoint: "", model: "" },
}

type Provider = keyof typeof presets

interface EndpointFormProps {
  editing?: Selection
  onDone: () => void
}

/** Adds an endpoint to the library, or replaces the edited entry. */
export function EndpointForm({ editing, onDone }: EndpointFormProps) {
  const client = useQueryClient()
  const models = useQuery(libraryOptions)
  const [provider, setProvider] = useState<Provider>(
    editing?.provider === "custom" ? "custom" : "dmr"
  )
  const preset = presets[provider]

  const keyInput = useRef<HTMLInputElement>(null)
  const [endpoint, setEndpoint] = useState(editing?.endpoint ?? preset.endpoint)
  const [model, setModel] = useState(editing?.model ?? preset.model)

  const keepsKey = editing?.hasKey && endpoint === editing.endpoint

  const [makeDefault, setMakeDefault] = useState(
    !models.data?.some((item) => item.status.state === "ready")
  )

  const save = useMutation({
    mutationKey: ["save-endpoint"],
    mutationFn: () => {
      const key = keyInput.current?.value.trim() || undefined

      return editing
        ? updateEndpoint({
            revision: editing.revision,
            provider,
            endpoint,
            model,
            key,
          })
        : addEndpoint({ provider, endpoint, model, key, makeDefault })
    },
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ["chats"] })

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
            <FieldLabel htmlFor="provider">Provider</FieldLabel>
            <Select
              disabled={save.isPending}
              value={provider}
              onValueChange={(value: Provider | null) => {
                if (!value) {
                  return
                }

                clearError()

                setProvider(value)
                setModel(presets[value].model)
                setEndpoint(presets[value].endpoint)

                if (keyInput.current) {
                  keyInput.current.value = ""
                }
              }}
            >
              <SelectTrigger id="provider" className="w-full">
                <SelectValue>{preset.label}</SelectValue>
              </SelectTrigger>
              <SelectContent>
                {Object.entries(presets).map(([id, item]) => (
                  <SelectItem key={id} value={id}>
                    {item.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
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
            <FieldDescription>
              {provider === "dmr"
                ? "Enable TCP access in Docker Model Runner."
                : "Use HTTPS for remote servers."}
            </FieldDescription>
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
                : "Only for servers that require one, such as a hosted API. Leave it blank for Docker Model Runner. Saved securely in your Mac’s Keychain."}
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
