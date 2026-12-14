/** The shell the app runs in, either a browser tab or the native desktop window. */
export interface Desktop {
  /** Whether the app runs in the native desktop window. */
  readonly isNative: boolean
  /** Subscribes to New Chat in this window and returns the listener cleanup. */
  onNewChat(handler: () => void): Promise<() => void>
  /** Updates New Chat availability while this window has focus. */
  setNewChatEnabled(enabled: boolean): Promise<void>
}
