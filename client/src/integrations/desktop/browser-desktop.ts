import type { Desktop } from "./desktop"

export const browserDesktop: Desktop = {
  isNative: false,
  onNewChat: () => Promise.resolve(() => {}),
  setNewChatEnabled: () => Promise.resolve(),
}
