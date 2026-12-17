/** A local file could not be read. The code is notFound when the file was moved or deleted. */
export class DesktopFileError extends Error {
  readonly code: string

  constructor(code: string, message: string) {
    super(message)

    this.code = code
  }
}

export interface Desktop {
  /** Subscribes to New Chat in this window and returns the listener cleanup. */
  onNewChat(handler: () => void): Promise<() => void>
  /** Calls the handler with whether this window is full screen, now and after every change, and returns the listener cleanup. */
  onFullscreenChange(
    handler: (fullscreen: boolean) => void
  ): Promise<() => void>
  /** Subscribes to Settings in the native menu and returns the listener cleanup. */
  onSettings(handler: () => void): Promise<() => void>
  /** Updates New Chat availability while this window has focus. */
  setNewChatEnabled(enabled: boolean): Promise<void>
  /** Asks for PDF files with the system picker and resolves their absolute paths, empty when cancelled. */
  pickPdfs(options: { multiple: boolean }): Promise<string[]>
  /** Reads a local PDF by absolute path. Rejects with DesktopFileError. */
  readPdf(path: string): Promise<ArrayBuffer>
  /** Forces light or dark appearance in every window, or follows the system when null. */
  setTheme(theme: "light" | "dark" | null): Promise<void>
  /** Opens an http or https address in the default browser. */
  openUrl(url: string): Promise<void>
  /** Shows a local PDF selected in Finder. Rejects with DesktopFileError. */
  revealPdf(path: string): Promise<void>
}
