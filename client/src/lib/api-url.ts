import { desktop } from "@/integrations/desktop"

const PACKAGED_DESKTOP_API_URL = "https://localhost"

const apiOrigin =
  import.meta.env.VITE_API_URL ||
  (desktop.isNative && import.meta.env.PROD ? PACKAGED_DESKTOP_API_URL : "")

/** Resolves an absolute API path such as /api/v1/chats against the API origin. */
export function apiUrl(path: string) {
  return `${apiOrigin}${path}`
}
