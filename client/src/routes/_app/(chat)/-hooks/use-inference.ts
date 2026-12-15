import { useSyncExternalStore } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import { chooseModel, type Selection } from "@/features/inference/api"
import { newChatModel, pickable } from "@/features/inference/models"
import {
  inferenceQueryOptions,
  modelsQueryOptions,
} from "@/features/inference/queries"
import { createStore } from "@/lib/store"

/** The model picked on the new chat page, kept until a chat starts with it. */
const newChatSelection = createStore<Selection | null>(null)

/**
 * The model a chat uses, or the one a new chat will use without a chat ID, with the models it can switch to.
 * Switching saves the choice of an existing chat and only remembers it for a new chat.
 */
export function useInference(chatId?: string) {
  const client = useQueryClient()

  const options = inferenceQueryOptions(chatId)
  const saved = useQuery(options)
  const library = useQuery(modelsQueryOptions())
  const draft = useSyncExternalStore(
    newChatSelection.subscribe,
    newChatSelection.get
  )

  let ready: Selection[] = pickable(library.data)

  const current = chatId ? saved.data : (draft ?? saved.data)
  if (
    chatId &&
    current?.endpoint &&
    !ready.some((item) => item.revision === current.revision)
  ) {
    ready = [
      current,
      ...ready.filter(
        (item) =>
          item.model !== current.model || item.endpoint !== current.endpoint
      ),
    ]
  }

  const selection = chatId
    ? ready.find((item) => item.revision === current?.revision)
    : (ready.find((item) => item.revision === draft?.revision) ??
      newChatModel(ready, saved.data))

  const change = useMutation({
    mutationFn: async ({
      item,
      expected,
    }: {
      item: Selection
      expected: string
    }) => (chatId ? chooseModel(item.revision, expected, chatId) : item),
    onSuccess: (value) => {
      if (chatId) {
        client.setQueryData(options.queryKey, value)
      } else {
        newChatSelection.set(value)
      }
    },
  })

  return {
    selection,
    current,
    ready,
    change,
    picker: {
      selection,
      current,
      models: ready,
      onChange: change.mutate,
      changing: change.isPending,
    },
    pinDraft: () => {
      if (!draft && selection) {
        newChatSelection.set(selection)
      }
    },
    reset: () => newChatSelection.set(null),
    unavailable: !selection,
    error: saved.error ?? library.error ?? change.error,
    reload: () => {
      change.reset()

      void saved.refetch()
      void library.refetch()
    },
  }
}
