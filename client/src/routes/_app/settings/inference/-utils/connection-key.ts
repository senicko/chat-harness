import type { Connection } from "@/features/inference/api"

/** Help text for the API key field of a connection form. */
export function keyHint({
  keepsKey,
  hadKey,
  custom,
}: {
  /** Whether the stored key stays in use when the field is left empty. */
  keepsKey: boolean
  /** Whether the connection being edited has a stored key. */
  hadKey: boolean
  custom: boolean
}): string {
  if (keepsKey) {
    return "Your key is stored in your Mac’s Keychain. Type a new key only to replace it."
  }

  if (hadKey) {
    return "Enter the key again to use it with the new URL."
  }

  if (custom) {
    return "Only for servers that require one. Saved securely in your Mac’s Keychain."
  }

  return "Saved securely in your Mac’s Keychain."
}

/** Whether submitting a connection form would leave the edited connection as it is. */
export function isUnchanged({
  editing,
  key,
  custom,
  endpoint,
}: {
  editing?: Connection
  /** The trimmed key typed into the form. */
  key: string
  custom: boolean
  endpoint: string
}): boolean {
  if (!editing) {
    return false
  }

  return !key && (!custom || endpoint === editing.endpoint)
}
