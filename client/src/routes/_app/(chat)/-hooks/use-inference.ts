import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import { chooseModel, type Selection } from "@/features/inference/api"
import { newChatModel, pickable, pinned } from "@/features/inference/models"
import {
  inferenceQueryOptions,
  modelsQueryOptions,
} from "@/features/inference/queries"
import { useNewChatSelection } from "@/store/use-new-chat-selection"

import type { ModelChange } from "../-components/inference-picker"

/**
 * The model a chat uses, or the one a new chat will use without a chat ID, with the models it can switch to.
 * Switching saves the choice of an existing chat and only remembers it for a new chat.
 */
export function useInference(chatId?: string) {
  const client = useQueryClient()

  const options = inferenceQueryOptions(chatId)
  const saved = useQuery(options)
  const library = useQuery(modelsQueryOptions())
  const choose = useNewChatSelection((state) => state.choose)
  const pin = useNewChatSelection((state) => state.pin)
  const clear = useNewChatSelection((state) => state.clear)

  const draftRevision = useNewChatSelection((state) =>
    chatId ? null : state.revision
  )

  let ready: Selection[] = pickable(library.data)

  const draft = ready.find((item) => item.revision === draftRevision)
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
    : (draft ?? newChatModel(ready, saved.data))

  const change = useMutation({
    mutationFn: ({ item, expected }: ModelChange) =>
      chooseModel(item.revision, expected, chatId),
    onSuccess: (value) => {
      client.setQueryData(options.queryKey, value)
    },
  })

  const choosing = change.isPending ? change.variables.item : undefined

  return {
    selection,
    change,
    picker: {
      selection: choosing ?? selection,
      current,
      models: ready,
      pinned: pinned(library.data),
      onChange: (request: ModelChange) => {
        if (chatId) {
          change.mutate(request)
        } else {
          choose(request.item.revision)
        }
      },
      changing: change.isPending,
    },
    pinDraft: () => {
      if (selection) {
        pin(selection.revision)
      }
    },
    reset: clear,
    unavailable: !selection,
    error: saved.error ?? library.error ?? change.error,
    reload: () => {
      change.reset()

      void saved.refetch()
      void library.refetch()
    },
  }
}
