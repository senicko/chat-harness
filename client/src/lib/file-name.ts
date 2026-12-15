/** The last segment of a file path, with either slash as separator. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).at(-1) || path
}
