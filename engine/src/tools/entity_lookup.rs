use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    arguments, document_search,
    documents::{
        MAX_OBSERVATION_BYTES, citation_rules, cite, cite_label, cite_url, fact_value, offer,
        quoted, unavailable,
    },
};
use crate::{
    application::knowledge::search::DocumentSearch,
    domain::{
        chat::tool::{Availability, Tool, ToolContext, ToolDefinition, ToolError, ToolOutput},
        knowledge::subject::{EntityFacts, SourcedFact},
    },
};

const NAME: &str = "lookUpEntity";
const FACTS: usize = 30;
const MAX_NAME_CHARS: usize = 120;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Arguments {
    name: String,
}

/// Lets the model read the facts that the documents of a chat state about a named entity.
pub struct LookUpEntityTool {
    search: Arc<DocumentSearch>,
    definition: ToolDefinition,
}

impl LookUpEntityTool {
    pub fn new(search: Arc<DocumentSearch>) -> Self {
        Self {
            search,
            definition: ToolDefinition {
                name: NAME.into(),
                description: concat!(
                    "Look up a concept, method, system, person or organization in the PDF ",
                    "documents attached to this chat. Returns facts read from every page about ",
                    "the entities whose names contain each word of the name, and the names of ",
                    "those entities."
                )
                .into(),
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "name": {
                            "type": "string",
                            "description": "The name of one entity, such as two-phase commit",
                            "minLength": 1,
                            "maxLength": MAX_NAME_CHARS
                        }
                    },
                    "required": ["name"],
                    "additionalProperties": false
                }),
            },
        }
    }
}

fn instructions() -> String {
    format!(
        "Call {NAME} with the name of one entity when a question asks what the documents say \
         about it as a whole, how it relates to other things, or for a list that spans the \
         documents. Its facts come from every page. Look up the other entity names it returns \
         when they fit the question better, and call {} to read the passages behind the facts.",
        document_search::NAME
    )
}

/// The model observation and the timeline details of the first count facts.
fn encode(found: &EntityFacts, count: usize) -> (Value, Value) {
    let facts = &found.facts[..count];

    let observation = json!({
        "entities": found.entities.iter().map(|entity| json!({
            "name": entity.name,
            "type": entity.kind,
            "mentions": entity.mentions,
        })).collect::<Vec<_>>(),
        "facts": facts.iter().map(|fact| fact_value(
            &fact.statement,
            cite(fact.document_id, &fact.document_name, fact.pages),
        )).collect::<Vec<_>>(),
    });
    let details = json!({
        "entities": found.entities.iter().map(|entity| json!({
            "name": entity.name,
            "kind": entity.kind,
            "mentions": entity.mentions,
        })).collect::<Vec<_>>(),
        "facts": facts.iter().map(details_fact).collect::<Vec<_>>(),
    });

    (observation, details)
}

fn details_fact(fact: &SourcedFact) -> Value {
    json!({
        "subject": fact.statement.subject,
        "predicate": fact.statement.predicate,
        "object": fact.statement.object,
        "confidence": fact.statement.confidence,
        "source": cite_label(&fact.document_name, fact.pages),
        "href": cite_url(fact.document_id, fact.pages),
    })
}

/// Drops the least relevant facts until the observation fits.
fn fitted(found: &EntityFacts) -> (Value, Value) {
    let mut count = found.facts.len();

    loop {
        let (observation, details) = encode(found, count);

        if count == 0 || observation.to_string().len() <= MAX_OBSERVATION_BYTES {
            return (observation, details);
        }

        count -= 1;
    }
}

#[async_trait]
impl Tool for LookUpEntityTool {
    fn definition(&self) -> &ToolDefinition {
        &self.definition
    }

    async fn availability(&self, context: ToolContext) -> Availability {
        offer(
            self.search.extracted(context.chat_id).await,
            "documents with facts",
            |_| instructions(),
        )
    }

    async fn execute(
        &self,
        context: ToolContext,
        arguments: Map<String, Value>,
    ) -> Result<ToolOutput, ToolError> {
        let Arguments { name } = arguments::parse(arguments)?;
        let name = arguments::text(&name, MAX_NAME_CHARS)?;

        let found = self
            .search
            .entity(context.chat_id, name, FACTS)
            .await
            .map_err(unavailable("entity lookup"))?;

        let (observation, details) = fitted(&found);
        let facts = details["facts"].as_array().map_or(0, Vec::len);

        let display = match (found.entities.len(), facts) {
            (0, _) => format!("Nothing named {}", quoted(name)),
            (_, 1) => format!("1 fact about {}", quoted(name)),
            (_, count) => format!("{count} facts about {}", quoted(name)),
        };

        Ok(ToolOutput {
            observation,
            display: Some(display),
            details: (facts > 0).then_some(details),
            instructions: (facts > 0).then(citation_rules),
        })
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::domain::knowledge::{
        lexical::Pages,
        subject::{EntityMatch, Statement},
    };

    fn found(facts: usize, object: &str) -> EntityFacts {
        EntityFacts {
            entities: vec![EntityMatch {
                name: "Two-Phase Commit".into(),
                kind: "method".into(),
                mentions: 4,
            }],
            facts: (0..facts)
                .map(|_| SourcedFact {
                    statement: Statement {
                        subject: "Two-Phase Commit".into(),
                        predicate: "is_a".into(),
                        object: object.into(),
                        confidence: 0.5,
                    },
                    document_id: Uuid::nil(),
                    document_name: "Book.pdf".into(),
                    pages: Pages { first: 4, last: 5 },
                })
                .collect(),
        }
    }

    #[test]
    fn observations_cite_facts_and_details_link_their_pages() {
        let (observation, details) = fitted(&found(1, "protocol"));

        assert_eq!(
            observation,
            json!({
                "entities": [{"name": "Two-Phase Commit", "type": "method", "mentions": 4}],
                "facts": [{
                    "subject": "Two-Phase Commit", "predicate": "is_a", "object": "protocol",
                    "confidence": 0.5, "cite": "[Book.pdf, pp. 4-5](pdf:00000000/4)"
                }]
            })
        );
        assert_eq!(
            details["facts"][0],
            json!({
                "subject": "Two-Phase Commit", "predicate": "is_a", "object": "protocol",
                "confidence": 0.5, "source": "Book.pdf, pp. 4-5", "href": "pdf:00000000/4"
            })
        );
    }

    #[test]
    fn large_results_keep_the_most_relevant_facts_that_fit() {
        let (observation, details) = fitted(&found(30, &"x".repeat(600)));
        let kept = observation["facts"].as_array().unwrap().len();

        assert!(observation.to_string().len() <= MAX_OBSERVATION_BYTES);
        assert!(kept > 0 && kept < 30);
        assert_eq!(details["facts"].as_array().unwrap().len(), kept);
    }
}
