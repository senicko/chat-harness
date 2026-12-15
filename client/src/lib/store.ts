/** A value held outside React that notifies its subscribers when it changes. */
export interface Store<T> {
  get(): T
  /** Replaces the value and notifies subscribers. */
  set(value: T): void
  /** Calls the listener after every change and returns the unsubscribe function. */
  subscribe(listener: () => void): () => void
}

/** Creates a store for useSyncExternalStore with the given initial value. */
export function createStore<T>(initial: T): Store<T> {
  let value = initial
  const listeners = new Set<() => void>()

  return {
    get: () => value,
    set: (next) => {
      value = next

      listeners.forEach((listener) => listener())
    },
    subscribe: (listener) => {
      listeners.add(listener)

      return () => {
        listeners.delete(listener)
      }
    },
  }
}
