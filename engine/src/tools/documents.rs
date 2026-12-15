use serde_json::{Value, json};

use crate::domain::{
    chat::tool::{Availability, ToolError},
    knowledge::{Document, DocumentId, lexical::Pages, subject::Statement},
};

/// The URL scheme of citation links, which open an attached PDF at a page.
pub(super) const CITE_SCHEME: &str = "pdf";

/// Observations are trimmed to fit this size.
pub(super) const MAX_OBSERVATION_BYTES: usize = 12 * 1024;

/// Offers a tool with instructions made from the listed documents. Hides it when there are none
/// or they could not be listed, naming them in the warning.
pub(super) fn offer(
    documents: anyhow::Result<Vec<Document>>,
    listed: &str,
    instructions: impl FnOnce(&[Document]) -> String,
) -> Availability {
    match documents {
        Ok(documents) if !documents.is_empty() => Availability::Offered {
            instructions: Some(instructions(&documents)),
        },
        Ok(_) => Availability::Hidden,
        Err(error) => {
            tracing::warn!("could not list {listed}: {error:#}");
            Availability::Hidden
        }
    }
}

/// Logs a failed operation and reports the tool as unavailable.
pub(super) fn unavailable(operation: &'static str) -> impl FnOnce(anyhow::Error) -> ToolError {
    move |error| {
        tracing::warn!("{operation} failed: {error:#}");
        ToolError::Unavailable
    }
}

/// A fact for the model, with the cite value of its source.
pub(super) fn fact_value(statement: &Statement, cite: String) -> Value {
    json!({
        "subject": statement.subject,
        "predicate": statement.predicate,
        "object": statement.object,
        "confidence": statement.confidence,
        "cite": cite,
    })
}

/// Wraps text in curly quotes for the activity timeline.
pub(super) fn quoted(text: &str) -> String {
    format!("\u{201c}{text}\u{201d}")
}

/// Citation rules for an answer that follows tool results with cite values.
pub(super) fn citation_rules() -> String {
    format!(
        "You MUST cite the documents in your answer using the exact format given.
- After every claim, add the cite value of the passage or fact it comes from, copied exactly, for example [Report, p. 12]({CITE_SCHEME}:1a2b3c4d/12).
- A citation MUST be that Markdown link. Never write a citation as plain text such as (Report, p. 12).
- Never change the label or the address of a cite value, and never invent one."
    )
}

/// A short key for a document in citation links, the last eight hex digits of its id.
fn cite_key(id: DocumentId) -> String {
    let hex = id.simple().to_string();

    hex[hex.len() - 8..].to_owned()
}

/// The address of a citation link to the first page of a page range.
pub(super) fn cite_url(document: DocumentId, pages: Pages) -> String {
    format!("{CITE_SCHEME}:{}/{}", cite_key(document), pages.first)
}

/// The label of a citation link, naming the document and its pages.
pub(super) fn cite_label(name: &str, pages: Pages) -> String {
    let name = name.replace('[', "(").replace(']', ")");

    if pages.first == pages.last {
        format!("{name}, p. {}", pages.first)
    } else {
        format!("{name}, pp. {}-{}", pages.first, pages.last)
    }
}

/// A Markdown link to the first page of a passage, labelled with the document and its pages.
pub(super) fn cite(document: DocumentId, name: &str, pages: Pages) -> String {
    format!(
        "[{}]({})",
        cite_label(name, pages),
        cite_url(document, pages)
    )
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn citation_keys_come_from_the_random_end_of_the_document_id() {
        let id = Uuid::parse_str("0193f7c2-1d2e-7abc-8def-0123456789ab").unwrap();

        assert_eq!(cite_key(id), "456789ab");
        assert_eq!(
            cite(id, "A [draft]", Pages { first: 3, last: 3 }),
            "[A (draft), p. 3](pdf:456789ab/3)"
        );
    }
}
