/** Whether a URL is an absolute http or https address. */
export function isWebUrl(url: string): boolean {
  if (!URL.canParse(url)) {
    return false
  }

  const { protocol } = new URL(url)

  return protocol === "http:" || protocol === "https:"
}

/** Whether a URL is a data URL, which carries its content inline. */
export function isDataUrl(url: string): boolean {
  return /^data:/i.test(url.trim())
}
