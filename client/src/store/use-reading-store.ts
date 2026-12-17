import { create } from "zustand"

import type { AttachmentId } from "@/features/attachments/api"
import type { ChatId } from "@/features/chats/api"

/** An attachment id, or the id of a tab that shows something else. */
export type TabId = string

export interface DocumentTabs {
  open: TabId[]
  active?: TabId
}

const NO_TABS: DocumentTabs = { open: [] }

/** Activates a tab, adding its tab at the end when it is not open yet. */
function openTab(tabs: DocumentTabs, id: TabId): DocumentTabs {
  const open = tabs.open.includes(id) ? tabs.open : [...tabs.open, id]

  return { open, active: id }
}

/** Closes a tab. Closing the active tab activates its right neighbour, or the left one at the end. */
function closeTab(tabs: DocumentTabs, id: TabId): DocumentTabs {
  const index = tabs.open.indexOf(id)
  if (index === -1) {
    return tabs
  }

  const open = tabs.open.filter((tab) => tab !== id)
  const active =
    tabs.active === id ? (open[index] ?? open[index - 1]) : tabs.active

  return { open, active }
}

/** A page to show in a document tab. Each request has its own number, so asking again scrolls again. */
interface PageRequest {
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

const NO_EMBED_OFFER: AttachmentId[] = []

const INITIAL: ReadingState = {
  tabs: NO_TABS,
  cardCollapsed: false,
  embedOffer: NO_EMBED_OFFER,
}

interface AttachOutcome {
  /** The attached document to open. */
  opened: AttachmentId
  /** Attached documents to offer for embedding. An empty list keeps the current offer. */
  embedOffer: AttachmentId[]
  /** Why some PDFs could not be attached. */
  failure?: string
}

interface ReadingStore {
  /** Reading state of the chats that have changed it. Other chats have no tabs, an expanded card and no embed offer. */
  chats: Partial<Record<ChatId, ReadingState>>
  /** Opens a document tab in a chat, scrolled to a page when one is given. */
  openDocument: (chatId: ChatId, id: AttachmentId, page?: number) => void
  /** Clears the page request of a chat once its document has scrolled to it. A newer request stays. */
  pageRequestShown: (chatId: ChatId, request: number) => void
  /** Activates a tab of a chat, opening it when needed. */
  showTab: (chatId: ChatId, id: TabId) => void
  closeTab: (chatId: ChatId, id: TabId) => void
  setCardCollapsed: (chatId: ChatId, cardCollapsed: boolean) => void
  dismissEmbedOffer: (chatId: ChatId) => void
  /** Clears the failure of the previous attach. */
  attachStarted: (chatId: ChatId) => void
  /** Opens an attached document, offers the new ones for embedding and shows why others failed. */
  attachFinished: (chatId: ChatId, outcome: AttachOutcome) => void
}

let pageRequests = 0

/** Open document tabs, the collapsed attachments card and a pending embed offer of each chat, kept in memory while the app runs. */
export const useReadingStore = create<ReadingStore>()((set) => {
  const update = (
    chatId: ChatId,
    change: (state: ReadingState) => ReadingState
  ) =>
    set(({ chats }) => ({
      chats: { ...chats, [chatId]: change(chats[chatId] ?? INITIAL) },
    }))

  return {
    chats: {},
    openDocument: (chatId, id, page) =>
      update(chatId, (state) => ({
        ...state,
        tabs: openTab(state.tabs, id),
        pageRequest:
          page === undefined
            ? state.pageRequest
            : { id, page, request: ++pageRequests },
      })),
    pageRequestShown: (chatId, request) =>
      update(chatId, (state) => ({
        ...state,
        pageRequest:
          state.pageRequest?.request === request
            ? undefined
            : state.pageRequest,
      })),
    showTab: (chatId, id) =>
      update(chatId, (state) => ({ ...state, tabs: openTab(state.tabs, id) })),
    closeTab: (chatId, id) =>
      update(chatId, (state) => ({ ...state, tabs: closeTab(state.tabs, id) })),
    setCardCollapsed: (chatId, cardCollapsed) =>
      update(chatId, (state) => ({ ...state, cardCollapsed })),
    dismissEmbedOffer: (chatId) =>
      update(chatId, (state) => ({ ...state, embedOffer: NO_EMBED_OFFER })),
    attachStarted: (chatId) =>
      update(chatId, (state) => ({ ...state, attachFailure: undefined })),
    attachFinished: (chatId, { opened, embedOffer, failure }) =>
      update(chatId, (state) => ({
        ...state,
        tabs: openTab(state.tabs, opened),
        embedOffer: embedOffer.length > 0 ? embedOffer : state.embedOffer,
        attachFailure: failure ?? state.attachFailure,
      })),
  }
})

/** Selects the open tabs of a chat. */
export const selectTabs = (chatId: ChatId) => (store: ReadingStore) =>
  store.chats[chatId]?.tabs ?? NO_TABS

/** Selects whether the attachments card of a chat is collapsed. */
export const selectCardCollapsed = (chatId: ChatId) => (store: ReadingStore) =>
  store.chats[chatId]?.cardCollapsed ?? false

/** Selects the newly attached documents a chat offers to embed. */
export const selectEmbedOffer = (chatId: ChatId) => (store: ReadingStore) =>
  store.chats[chatId]?.embedOffer ?? NO_EMBED_OFFER

/** Selects why some PDFs of the last attach to a chat failed, if any did. */
export const selectAttachFailure = (chatId: ChatId) => (store: ReadingStore) =>
  store.chats[chatId]?.attachFailure

/** Selects the page request of a chat while it asks for the given document. */
export const selectPageRequest =
  (chatId: ChatId, id: AttachmentId) => (store: ReadingStore) => {
    const pageRequest = store.chats[chatId]?.pageRequest

    return pageRequest?.id === id ? pageRequest : undefined
  }
