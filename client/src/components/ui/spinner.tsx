import { cn } from "cn"

const SPOKES = 8

/** A macOS style activity indicator of spokes that fade around the circle. */
function Spinner({ className, ...props }: React.ComponentProps<"svg">) {
  return (
    <svg
      data-slot="spinner"
      role="status"
      aria-label="Loading"
      viewBox="0 0 16 16"
      fill="none"
      className={cn(
        "size-4 animate-[spin_0.8s_steps(8)_infinite] motion-reduce:animate-[spin_2.4s_steps(8)_infinite]",
        className
      )}
      {...props}
    >
      {Array.from({ length: SPOKES }, (_, index) => (
        <line
          key={index}
          x1="8"
          y1="1.75"
          x2="8"
          y2="4.75"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          opacity={(index + 1) / SPOKES}
          transform={`rotate(${(index * 360) / SPOKES} 8 8)`}
        />
      ))}
    </svg>
  )
}

export { Spinner }
