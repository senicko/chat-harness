import { invoke } from "@tauri-apps/api/core"
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow"

import type { Desktop } from "./desktop"

export const tauriDesktop: Desktop = {
  isNative: true,
  onNewChat: (handler) => getCurrentWebviewWindow().listen("new-chat", handler),
  setNewChatEnabled: (enabled) => invoke("set_new_chat_enabled", { enabled }),
}
