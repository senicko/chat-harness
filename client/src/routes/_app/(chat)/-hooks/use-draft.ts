import { useSyncExternalStore } from "react"

/** Draft key of the new chat page. */
export const NEW_CHAT_DRAFT = "new"

const drafts = new Map<string, string>()

const listeners = new Set<() => void>()

function subscribe(listener: () => void) {
  listeners.add(listener)

  return () => listeners.delete(listener)
}

function setDraft(key: string, value: string) {
  if (value === "") {
    drafts.delete(key)
  } else {
    drafts.set(key, value)
  }

  listeners.forEach((listener) => listener())
}

/** The unsent prompt of a chat, kept in memory while the app runs. */
export function useDraft(key: string) {
  const draft = useSyncExternalStore(subscribe, () => drafts.get(key) ?? "")

  return [draft, (value: string) => setDraft(key, value)] as const
}

/** Puts a prompt that failed to send back into its draft unless the user typed a new one. */
export function restoreDraft(key: string, prompt: string) {
  if (!drafts.has(key)) {
    setDraft(key, prompt)
  }
}
