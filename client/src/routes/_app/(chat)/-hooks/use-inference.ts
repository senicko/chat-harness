import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  chooseModel,
  inferenceOptions,
  libraryOptions,
  newChatModel,
  type Selection,
} from "@/features/chats/inference"

const draftKey = ["new-chat-selection"] as const

export function useInference(chatId?: string) {
  const client = useQueryClient()

  const options = inferenceOptions(chatId)
  const saved = useQuery(options)
  const library = useQuery(libraryOptions)

  const { data: draft } = useQuery<Selection | null>({
    queryKey: draftKey,
    queryFn: () => null,
    enabled: false,
    gcTime: Infinity,
  })

  let ready: Selection[] =
    library.data?.filter((item) => item.status.state === "ready") ?? []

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
    onSuccess: (value) =>
      client.setQueryData(chatId ? options.queryKey : draftKey, value),
  })

  return {
    selection,
    current,
    ready,
    change,
    pinDraft: () => {
      if (!draft && selection) {
        client.setQueryData(draftKey, selection)
      }
    },
    reset: () => client.setQueryData(draftKey, null),
    unavailable: !selection,
    error: saved.error ?? library.error ?? change.error,
    reload: () => {
      change.reset()

      void saved.refetch()
      void library.refetch()
    },
  }
}
