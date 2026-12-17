import { canEmbed } from "@/features/attachments/api"
import type { ChatId, Message } from "@/features/chats/api"
import {
  selectAttachFailure,
  selectCardCollapsed,
  selectEmbedOffer,
  selectTabs,
  useReadingStore,
  type TabId,
} from "@/store/use-reading-store"

import { citedAttachment, parseCitation } from "../-utils/citations"
import { graphTabs } from "../-utils/graph-tabs"
import { openDocuments } from "../-utils/open-documents"
import type { useAttachments } from "./use-attachments"

type ChatAttachments = Pick<
  ReturnType<typeof useAttachments>,
  "attachments" | "error" | "embed"
>

/**
 * Reading state of a chat: the document pane tabs of its attachments and of the graphs in its
 * messages, the attachments card, the links that open in the pane and the offer to embed newly
 * attached documents.
 */
export function useReadingPane(
  chatId: ChatId,
  attachments: ChatAttachments,
  messages: Message[]
) {
  const tabs = useReadingStore(selectTabs(chatId))
  const cardCollapsed = useReadingStore(selectCardCollapsed(chatId))
  const embedOffer = useReadingStore(selectEmbedOffer(chatId))
  const attachFailure = useReadingStore(selectAttachFailure(chatId))
  const openDocument = useReadingStore((state) => state.openDocument)
  const showTab = useReadingStore((state) => state.showTab)
  const closeTab = useReadingStore((state) => state.closeTab)
  const setCardCollapsed = useReadingStore((state) => state.setCardCollapsed)
  const dismissEmbedOffer = useReadingStore((state) => state.dismissEmbedOffer)

  const documents = openDocuments(
    tabs,
    attachments.attachments,
    graphTabs(messages)
  )

  const openCitation = (url: string) => {
    const citation = parseCitation(url)
    const attachment =
      citation && citedAttachment(attachments.attachments, citation)

    if (citation && attachment) {
      openDocument(chatId, attachment.id, citation.page)
    }
  }

  return {
    documents,
    cardCollapsed,
    setCardCollapsed: (collapsed: boolean) =>
      setCardCollapsed(chatId, collapsed),
    openCitation,
    openGraph: (id: TabId) => showTab(chatId, id),
    showTab: (id: TabId) => showTab(chatId, id),
    closeTab: (id: TabId) => closeTab(chatId, id),
    attachmentsError:
      attachments.error ?? (attachFailure ? new Error(attachFailure) : null),
    embedDocuments: attachments.attachments.filter(
      (attachment) => embedOffer.includes(attachment.id) && canEmbed(attachment)
    ),
    acceptEmbedOffer: () => {
      attachments.embed(embedOffer)

      dismissEmbedOffer(chatId)
    },
    dismissEmbedOffer: () => dismissEmbedOffer(chatId),
  }
}
