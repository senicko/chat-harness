import assert from "node:assert/strict"
import { createInterface } from "node:readline"
import { Readable } from "node:stream"

const api = "http://localhost:12434/engines/v1"
const model = "ai/gemma4:26b-a4b-qat"
const options = () => ({
  redirect: "error",
  signal: AbortSignal.timeout(120_000),
})
const models = await fetch(`${api}/models`, options())
assert.ok(models.ok, `Model list failed with HTTP ${models.status}`)
const installed = (await models.json()).data.map(({ id }) => id)
assert.ok(
  installed.includes(model) || installed.includes(`docker.io/${model}`),
  `Install ${model} before running this experiment`,
)

const clock = {
  name: "get_current_time",
  description:
    "Read the current date and time in the requested IANA time zone. Use for questions about now.",
  parameters: {
    type: "object",
    properties: {
      time_zone: {
        type: "string",
        description: "IANA time zone, e.g. Europe/Warsaw",
      },
    },
    required: ["time_zone"],
    additionalProperties: false,
  },
}

/** Formats the fixed test instant or live clock reading in the requested zone and UTC. */
function readClock(timeZone) {
  const now = process.argv.includes("--live")
    ? new Date()
    : new Date("2026-12-13T13:37:52Z")

  const parts = new Intl.DateTimeFormat("en-GB", {
    timeZone,
    timeZoneName: "longOffset",
    hourCycle: "h23",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).formatToParts(now)

  const { year, month, day, hour, minute, second, timeZoneName } =
    Object.fromEntries(parts.map(({ type, value }) => [type, value]))
  const offset = timeZoneName.slice(3) || "+00:00"

  return {
    time_zone: timeZone,
    local_time: `${year}-${month}-${day}T${hour}:${minute}:${second}${offset}`,
    utc_time: now.toISOString().replace(/\.\d+Z$/, "Z"),
  }
}

/** Reads one streamed model round with single-line SSE events and at most one call. */
async function complete(messages, choice) {
  const response = await fetch(`${api}/chat/completions`, {
    ...options(),
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      model,
      stream: true,
      chat_template_kwargs: { enable_thinking: true },
      messages,
      tools: [{ type: "function", function: clock }],
      tool_choice: choice,
      temperature: 0,
      max_tokens: 512,
    }),
  })
  assert.ok(response.ok, `Chat completion failed with HTTP ${response.status}`)

  let content = "",
    finish,
    id,
    name
  const fragments = []
  const input = Readable.fromWeb(response.body)

  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    if (!line.startsWith("data:")) {
      continue
    }

    const data = line.slice(5).trim()
    if (data === "[DONE]") {
      assert.ok(finish, "Missing finish reason")
      console.log(choice, { finish, fragments: fragments.length, content })
      return { finish, content, id, name, args: fragments.join("") }
    }

    const event = JSON.parse(data)
    assert.ok(!event.error, "Model stream error")
    if (event.choices?.length === 0 && event.usage) {
      continue
    }

    assert.equal(event.choices.length, 1)
    assert.ok(!finish, "Extra choice after finish")

    const { delta, finish_reason } = event.choices[0]
    content += delta?.content ?? ""

    for (const part of delta?.tool_calls ?? []) {
      assert.equal(choice, "auto")
      assert.equal(part.index, 0)
      if (part.type) {
        assert.equal(part.type, "function")
      }

      id ??= part.id
      name ??= part.function?.name

      if (part.id) {
        assert.equal(part.id, id)
      }
      if (part.function?.name) {
        assert.equal(part.function.name, name)
      }
      if (part.function?.arguments) {
        fragments.push(part.function.arguments)
      }
    }

    finish = finish_reason
  }

  throw new Error("Missing [DONE]")
}

const messages = [
  {
    role: "user",
    content:
      "What time is it in Warsaw right now? Use the clock and answer with the date, HH:MM:SS and UTC offset.",
  },
]

const { finish, content, id, name, args } = await complete(messages, "auto")
assert.equal(finish, "tool_calls")
assert.ok(id)
assert.equal(name, clock.name)
const input = JSON.parse(args)
assert.deepEqual(input, { time_zone: "Europe/Warsaw" })

const result = readClock(input.time_zone)
console.log(name, result)

messages.push(
  {
    role: "assistant",
    content: content || null,
    tool_calls: [{ id, type: "function", function: { name, arguments: args } }],
  },
  { role: "tool", tool_call_id: id, content: JSON.stringify(result) },
)

const answer = await complete(messages, "none")
assert.equal(answer.finish, "stop")

const [date, time] = result.local_time.split("T")
for (const part of [date, time.slice(0, 8), time.slice(8)]) {
  assert.ok(
    answer.content.includes(part),
    `Expected literal ${part} in the answer`,
  )
}
