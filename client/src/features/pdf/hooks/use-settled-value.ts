import { useEffect, useState } from "react"

/** The value once it has stopped changing for the given delay. Starts with the first value. */
export function useSettledValue<T>(value: T, delayMs: number) {
  const [settled, setSettled] = useState(value)

  useEffect(() => {
    const timeout = setTimeout(() => setSettled(value), delayMs)

    return () => clearTimeout(timeout)
  }, [value, delayMs])

  return settled
}
