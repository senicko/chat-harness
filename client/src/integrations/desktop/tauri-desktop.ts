import { setTheme } from "@tauri-apps/api/app"
import { invoke } from "@tauri-apps/api/core"
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow"
import { open } from "@tauri-apps/plugin-dialog"
import { openUrl } from "@tauri-apps/plugin-opener"

import { DesktopFileError, type Desktop } from "./desktop"

function fileError(error: unknown) {
  if (error && typeof error === "object" && "code" in error) {
    const message = "message" in error ? String(error.message) : ""

    return new DesktopFileError(String(error.code), message)
  }

  return new DesktopFileError("unreadable", String(error))
}

export const tauriDesktop: Desktop = {
  onSettings: (handler) =>
    getCurrentWebviewWindow().listen("open-settings", handler),
  onNewChat: (handler) => getCurrentWebviewWindow().listen("new-chat", handler),
  onFullscreenChange: async (handler) => {
    const current = getCurrentWebviewWindow()
    const update = async () => handler(await current.isFullscreen())
    const unlisten = await current.onResized(() => {
      update().catch(console.error)
    })

    await update()

    return unlisten
  },
  setNewChatEnabled: (enabled) => invoke("set_new_chat_enabled", { enabled }),
  setTheme: (theme) => setTheme(theme),
  openUrl: (url) => openUrl(url),
  revealPdf: async (path) => {
    try {
      await invoke("reveal_document", { path })
    } catch (error) {
      throw fileError(error)
    }
  },
  pickPdfs: async ({ multiple }) => {
    const picked = await open({
      multiple,
      directory: false,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    })

    if (picked === null) {
      return []
    }

    return Array.isArray(picked) ? picked : [picked]
  },
  readPdf: async (path) => {
    try {
      return await invoke<ArrayBuffer>("read_document", { path })
    } catch (error) {
      throw fileError(error)
    }
  },
}
