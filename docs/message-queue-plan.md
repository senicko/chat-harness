# Queue design decisions

While a reply is generating, the empty composer offers **Stop generating**. Typing a message restores **Send**. Sending queues a follow-up. **Send now** under the queue asks the engine to stop the active reply and answer with the new information.

See the [implementation map](message-queue-implementation.md) for the Rust interfaces, SQL transactions, cancellation points and React changes.

## What the user sees

Suppose the first prompt is “Plan a weekend in Kraków.” While the assistant is writing, the user sends “We have one day” and then “No museums.”

| Action | First reply | Next model input |
| --- | --- | --- |
| Wait | Finishes normally | Original request, completed answer, then both corrections in order |
| Click **Stop generating** | Keeps the visible fragment marked **Interrupted** | Both corrections stay queued until the user resumes or submits another message |
| Click **Send now** under the stack | Keeps the visible fragment marked **Interrupted** | Original request and both corrections in order, omitting the unfinished answer |
| Click after the next reply has started | Stays finished | The new reply continues undisturbed |

The model produces **one answer for all waiting messages**. Corrections often build on each other. Answering each separately could produce an entire one-day itinerary before the model learns to skip museums. Keep separate bubbles with a small **Queued · Send now** control under the last one. When several are waiting, show the count, for example **2 queued · Send now**.

Excluding the fragment favors corrections. It makes “expand on your second point” ambiguous if that point only appears in the fragment. If that use case is common, include the visible partial answer with an interruption marker instead. Keep reasoning and private tool exchanges out of future prompts either way.

## Where should the queue live?

| Approach | What it takes | Main trade-off |
| --- | --- | --- |
| React owns the queue | Store waiting prompts per chat. Submit them on a terminal event. Add a engine interrupt command. | Smallest prototype. Closing the app stops delivery. Two windows can disagree about who should send. |
| One in-memory worker per chat | Route commands to a Tokio task that owns a FIFO and the active reply. Expose waiting messages in history. | Continues after navigation. A engine restart loses acknowledged messages. Requires worker lifetime management. |
| **SQLite owns waiting messages** | Add a queued user status, transactional admission and completion, and one in-process stop signal per running reply. | Survives refresh and preserves waiting input across restarts. Requires a migration and concurrency tests. |

The app uses SQLite. The transcript already needs to display queued messages. Using those rows as the queue gives every client the same history. The engine keeps a short-lived in-memory replay log for each reply.

## What happens when two actions race?

A **round** is one provider request. A **turn** produces one assistant reply, possibly across several rounds and tool calls. The **chat** decides when to start another turn. Each turn gets fixed input, so an extra tool call cannot accidentally pick up a follow-up.

**Submit versus finish.** Both operations run transactions on a single SQLite connection. If submission wins, the finishing turn sees the new prompt. If completion wins, submission sees either the next turn or an idle chat. Checking for waiting work before closing a reply in a separate transaction could strand a prompt. The unique index alone only prevents overlapping replies.

**Stop versus Send now.** Each command targets an assistant ID. The coordinator accepts the first interruption for that ID, records whether to pause or advance, and wakes the turn. When the coordinator removes the registration, further clicks are stale. A late click cannot stop a newer reply.

## From a correction to the next reply

Here A and B are separate assistant message IDs. The UI can unsubscribe once the engine accepts the correction. Generation and queue processing continue while the engine runs.

```mermaid
sequenceDiagram
    participant UI as React
    participant C as Chat service and coordinator
    participant DB as SQLite
    participant R as TurnRunner
    participant E as In-memory event log
    Note over UI,E: Reply A is streaming
    UI->>C: Submit a correction
    C->>DB: Save queued input Q
    C-->>UI: Queued Q
    alt Stop generating
        UI->>C: Stop A
        C->>R: Interrupt A and pause the queue
        R-->>C: A interrupted
        C->>DB: Save A and leave Q queued
        C->>E: Close A as interrupted
    else Send now or natural completion
        opt Send now
            UI->>C: Send Q now, expecting A
            C->>R: Interrupt A if Q is still waiting for A
        end
        R-->>C: A completed or interrupted
        C->>DB: Finalize A, admit Q and create B atomically
        C->>E: Start B and close A
        C->>R: Run B with fresh history including Q
    end
    UI->>C: Refresh history after A ends
```

See the [queue guide](message-queue.md) for wire formats, restart behavior and the cancellation contract for tools.
