/** Returns how many pixels the element sticks out past the right edge of the content area of the
 * nearest ancestor that clips its content, or of the window when none does, plus the given margin.
 * The content area leaves out the ancestor's scrollbar. Zero when it fits. */
export function rightOverflow(element: HTMLElement, margin = 0): number {
  let edge = document.documentElement.clientWidth

  for (
    let parent = element.parentElement;
    parent;
    parent = parent.parentElement
  ) {
    if (getComputedStyle(parent).overflowX !== "visible") {
      edge =
        parent.getBoundingClientRect().left +
        parent.clientLeft +
        parent.clientWidth

      break
    }
  }

  return Math.max(0, element.getBoundingClientRect().right + margin - edge)
}
