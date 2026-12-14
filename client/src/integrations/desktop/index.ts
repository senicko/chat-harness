import { isTauri } from "@tauri-apps/api/core"

import { browserDesktop } from "./browser-desktop"
import type { Desktop } from "./desktop"
import { tauriDesktop } from "./tauri-desktop"

export type { Desktop } from "./desktop"

export const desktop: Desktop = isTauri() ? tauriDesktop : browserDesktop
