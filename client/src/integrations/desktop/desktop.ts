export interface Desktop {
  /** Subscribes to New Chat in this window and returns the listener cleanup. */
  onNewChat(handler: () => void): Promise<() => void>
  /** Opens app settings from the native menu. */
  onSettings(handler: () => void): Promise<() => void>
  /** Updates New Chat availability while this window has focus. */
  setNewChatEnabled(enabled: boolean): Promise<void>
  /** Forces light or dark appearance in every window, or follows the system when null. */
  setTheme(theme: "light" | "dark" | null): Promise<void>
}
