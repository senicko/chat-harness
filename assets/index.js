const form = document.querySelector("form");
const input = document.getElementById("chat_input");
const button = document.getElementById("send_button");
const messages = document.getElementById("messages");

const history = [];

form.addEventListener("submit", async (event) => {
    event.preventDefault();

    const prompt = input.value.trim();
    if (!prompt) {
        return;
    }

    setBusy(true);
    addMessage(`You: ${prompt}`);
    input.value = "";

    const answer = addMessage("");
    const conversation = [...history, { role: "user", content: prompt }];

    try {
        const id = await createMessage(conversation);
        const reply = await streamAnswer(id, answer);

        history.push(
            { role: "user", content: prompt },
            { role: "assistant", content: reply },
        );
    } catch (error) {
        answer.textContent = `Error: ${error.message}`;
    } finally {
        setBusy(false);
    }
});

async function createMessage(conversation) {
    const response = await fetch("/api/v1/messages", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ messages: conversation }),
    });

    if (!response.ok) {
        const problem = await response.json().catch(() => ({}));
        throw new Error(problem.detail ?? problem.title ?? response.statusText);
    }

    const { id } = await response.json();

    return id;
}

function streamAnswer(id, answer) {
    return new Promise((resolve, reject) => {
        const events = new EventSource(`/api/v1/messages/${id}/events`);
        let text = "";

        events.addEventListener("delta", (event) => {
            text += JSON.parse(event.data).text;
            // Unlike textContent, innerText renders line breaks as <br>.
            answer.innerText = text;
        });

        events.addEventListener("finished", () => {
            events.close();
            resolve(text);
        });

        events.addEventListener("failed", () => {
            events.close();
            reject(new Error("generation failed"));
        });

        // EventSource reconnects on its own unless the server rejected the stream.
        events.addEventListener("error", () => {
            if (events.readyState === EventSource.CLOSED) {
                reject(new Error("connection lost"));
            }
        });
    });
}

function addMessage(text) {
    const item = document.createElement("li");
    item.textContent = text;
    messages.appendChild(item);

    return item;
}

function setBusy(busy) {
    input.disabled = busy;
    button.disabled = busy;
    messages.setAttribute("aria-busy", String(busy));

    if (!busy) {
        input.focus();
    }
}
