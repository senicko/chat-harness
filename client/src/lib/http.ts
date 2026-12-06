const PROBLEM_JSON = "application/problem+json"

/** Error body as specified in RFC 9457. */
export interface ProblemDetails {
  type: string
  title: string
  status: number
  detail?: string
}

export class HttpError extends Error {
  readonly status: number
  readonly problem: ProblemDetails | undefined

  constructor(status: number, problem?: ProblemDetails) {
    super(
      problem?.detail ??
        problem?.title ??
        `Request failed with status ${status}`
    )
    this.name = "HttpError"
    this.status = status
    this.problem = problem
  }
}

/** Sends a JSON request and parses the JSON response. Throws HttpError for non 2xx responses. */
export async function requestJson<T>(
  method: "GET" | "POST",
  url: string,
  body?: unknown
): Promise<T> {
  const response = await fetch(url, {
    method,
    headers:
      body === undefined ? undefined : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  })

  if (!response.ok) {
    const isProblem = response.headers
      .get("Content-Type")
      ?.startsWith(PROBLEM_JSON)
    const problem = isProblem
      ? ((await response.json()) as ProblemDetails)
      : undefined

    throw new HttpError(response.status, problem)
  }

  return (await response.json()) as T
}
