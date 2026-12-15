import { useSyncExternalStore } from "react"

import type { ChatId } from "@/features/chats/api"
import type { AttachmentId } from "@/features/attachments/api"
import { createStore } from "@/lib/store"

import {
  NO_TABS,
  closeTab,
  openTab,
  type DocumentTabs,
} from "../-utils/document-tabs"

/** A page to show in a document tab. Each request has its own number, so asking again scrolls again. */
export interface PageRequest {
  id: AttachmentId
  page: number
  request: number
}

interface ReadingState {
  tabs: DocumentTabs
  pageRequest?: PageRequest
  cardCollapsed: boolean
  /** Newly attached documents the user is asked to embed. */
  embedOffer: AttachmentId[]
  /** Why some PDFs of the last attach could not be attached. */
  attachFailure?: string
}

const INITIAL: ReadingState = {
  tabs: NO_TABS,
  cardCollapsed: false,
  embedOffer: [],
}

const states = createStore<ReadonlyMap<ChatId, ReadingState>>(new Map())

let pageRequests = 0

function update(chatId: ChatId, change: (state: ReadingState) => ReadingState) {
  const next = new Map(states.get())

  next.set(chatId, change(next.get(chatId) ?? INITIAL))

  states.set(next)
}

/** Opens a document tab in a chat, scrolled to a page when one is given. */
export function openDocument(chatId: ChatId, id: AttachmentId, page?: number) {
  update(chatId, (state) => ({
    ...state,
    tabs: openTab(state.tabs, id),
    pageRequest:
      page === undefined
        ? state.pageRequest
        : { id, page, request: ++pageRequests },
  }))
}

/** Asks the user whether to embed documents that were just attached. Does nothing for an empty list. */
export function offerEmbedding(chatId: ChatId, ids: AttachmentId[]) {
  if (ids.length > 0) {
    update(chatId, (state) => ({ ...state, embedOffer: ids }))
  }
}

/** Shows why some PDFs could not be attached, or clears the message when undefined. */
export function reportAttachFailure(
  chatId: ChatId,
  attachFailure: string | undefined
) {
  update(chatId, (state) => ({ ...state, attachFailure }))
}

/** Open document tabs, the collapsed attachments card and a pending embed offer of a chat, kept in memory while the app runs. */
export function useReadingState(chatId: ChatId) {
  const state = useSyncExternalStore(
    states.subscribe,
    () => states.get().get(chatId) ?? INITIAL
  )

  return {
    ...state,
    openDocument: (id: AttachmentId, page?: number) =>
      openDocument(chatId, id, page),
    closeDocument: (id: AttachmentId) =>
      update(chatId, (state) => ({ ...state, tabs: closeTab(state.tabs, id) })),
    setCardCollapsed: (cardCollapsed: boolean) =>
      update(chatId, (state) => ({ ...state, cardCollapsed })),
    dismissEmbedOffer: () =>
      update(chatId, (state) => ({ ...state, embedOffer: [] })),
  }
}
