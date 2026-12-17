import { useRef, useState, type FormEvent } from "react"
import { useQueryClient, useMutation } from "@tanstack/react-query"

import { InfoTip } from "@/components/info-tip"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import {
  Field,
  FieldGroup,
  FieldError,
  FieldLabel,
  FieldDescription,
} from "@/components/ui/field"
import { invalidateChanged } from "@/features/chats/changes"
import {
  addConnection,
  updateConnection,
  type Connection,
  type ConnectionProvider,
} from "@/features/inference/api"
import { PROVIDER_NAMES } from "@/features/inference/models"
import { inferenceKeys } from "@/features/inference/queries"

import { isUnchanged, keyHint } from "../-utils/connection-key"
import { ProviderModels } from "./provider-models"

const PROVIDERS: ConnectionProvider[] = ["openai", "anthropic", "custom"]

const NOTES: Record<ConnectionProvider, string> = {
  custom:
    "Any server with a Chat Completions API, such as LM Studio, Ollama or vLLM. Add its model IDs after connecting.",
  openai:
    "Uses the OpenAI Responses API. Starts with gpt-6.1-terra and gpt-6-luna, and you can add more model IDs.",
  anthropic:
    "Uses the Claude Messages API. Starts with claude-sonnet-5-5 and claude-haiku-5-5, and you can add more model IDs.",
}

const KEY_PLACEHOLDERS: Record<ConnectionProvider, string> = {
  custom: "sk-…",
  openai: "sk-…",
  anthropic: "sk-ant-…",
}

interface ConnectionFormProps {
  editing?: Connection
  /** Hosted providers that are already connected and cannot be added again. */
  connected: ConnectionProvider[]
  /** Called with the new connection after connecting, and with nothing otherwise. */
  onDone: (connected?: Connection) => void
}

/** Connects a provider, or saves a new key or server URL for an existing connection. */
export function ConnectionForm({
  editing,
  connected,
  onDone,
}: ConnectionFormProps) {
  const client = useQueryClient()
  const keyInput = useRef<HTMLInputElement>(null)

  const choices = editing
    ? [editing.provider]
    : PROVIDERS.filter(
        (provider) => provider === "custom" || !connected.includes(provider)
      )

  const [provider, setProvider] = useState(editing?.provider ?? choices[0])
  const [endpoint, setEndpoint] = useState(
    editing?.provider === "custom" ? editing.endpoint : ""
  )

  const custom = provider === "custom"
  const keepsKey = editing?.hasKey && (!custom || endpoint === editing.endpoint)

  const save = useMutation({
    mutationKey: inferenceKeys.saveConnection,
    mutationFn: () => {
      const settings = {
        provider,
        endpoint: custom ? endpoint : undefined,
        key: keyInput.current?.value.trim() || undefined,
      }

      return editing
        ? updateConnection({ id: editing.id, ...settings })
        : addConnection(settings)
    },
    onSuccess: async (saved) => {
      await invalidateChanged(
        client,
        editing ? "updateConnection" : "addConnection"
      )

      onDone(editing ? undefined : saved)
    },
  })

  function clearError() {
    if (save.isError) {
      save.reset()
    }
  }

  function clearKey() {
    if (keyInput.current) {
      keyInput.current.value = ""
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault()

    const unchanged = isUnchanged({
      editing,
      key: keyInput.current?.value.trim() ?? "",
      custom,
      endpoint,
    })

    if (unchanged) {
      onDone()
    } else if (!save.isPending) {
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
              disabled={save.isPending || choices.length === 1}
              value={provider}
              onValueChange={(value) => {
                if (value) {
                  setProvider(value)

                  clearKey()
                  clearError()
                }
              }}
            >
              <SelectTrigger id="provider" className="w-full">
                <SelectValue>{PROVIDER_NAMES[provider]}</SelectValue>
              </SelectTrigger>
              <SelectContent>
                {choices.map((choice) => (
                  <SelectItem key={choice} value={choice}>
                    {PROVIDER_NAMES[choice]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {!editing && <FieldDescription>{NOTES[provider]}</FieldDescription>}
          </Field>
          {custom && (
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

                  clearKey()
                }}
                placeholder="http://localhost:1234/v1/chat/completions"
              />
              <FieldDescription>
                Use HTTPS for remote servers. A URL ending in /v1/responses uses
                the Responses API.
              </FieldDescription>
            </Field>
          )}
          <Field>
            <div className="flex items-center gap-1.5">
              <FieldLabel htmlFor="api-key">
                {keepsKey ? "New API key" : "API key"}
                {custom && (
                  <span className="font-normal text-muted-foreground">
                    Optional
                  </span>
                )}
              </FieldLabel>
              <InfoTip label="About the API key">
                {keyHint({
                  keepsKey: !!keepsKey,
                  hadKey: !!editing?.hasKey,
                  custom,
                })}
              </InfoTip>
            </div>
            <Input
              id="api-key"
              ref={keyInput}
              type="password"
              required={!custom && !keepsKey}
              autoComplete="new-password"
              placeholder={
                keepsKey ? "••••••••••••••••" : KEY_PLACEHOLDERS[provider]
              }
            />
          </Field>
          {editing && custom && endpoint !== editing.endpoint && (
            <FieldDescription>
              Chats that use the current URL keep it until you switch them.
            </FieldDescription>
          )}
          {editing && <ProviderModels connectionId={editing.id} />}
          <FieldError>{save.error?.message}</FieldError>
        </FieldGroup>
      </fieldset>
      <div className="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          disabled={save.isPending}
          onClick={() => onDone()}
        >
          Cancel
        </Button>
        <Button type="submit" disabled={save.isPending}>
          {save.isPending ? "Saving…" : editing ? "Save" : "Connect"}
        </Button>
      </div>
    </form>
  )
}
