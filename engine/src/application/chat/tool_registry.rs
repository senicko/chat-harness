use std::{collections::HashSet, sync::Arc};

use anyhow::ensure;

use crate::domain::chat::tool::{Availability, Tool, ToolContext, ToolDefinition};

/// The tools offered in one turn.
#[derive(Default)]
pub struct Offer {
    tools: Vec<Arc<dyn Tool>>,
    definitions: Vec<ToolDefinition>,
    /// Instructions of the offered tools, in advertisement order.
    pub instructions: Vec<String>,
}

impl Offer {
    /// Describes the offered tools to the model, in advertisement order.
    pub fn definitions(&self) -> &[ToolDefinition] {
        &self.definitions
    }

    /// Returns the offered tool with exactly this name, or None when the model may not call it.
    pub fn tool(&self, name: &str) -> Option<&dyn Tool> {
        self.definitions
            .iter()
            .position(|definition| definition.name == name)
            .map(|index| self.tools[index].as_ref())
    }
}

#[derive(Default)]
pub struct ToolRegistry {
    tools: Vec<Arc<dyn Tool>>,
}

impl ToolRegistry {
    /// Registers tools in advertisement order and rejects invalid or duplicate names.
    pub fn new(tools: Vec<Arc<dyn Tool>>) -> anyhow::Result<Self> {
        let mut names = HashSet::new();

        for tool in &tools {
            let name = &tool.definition().name;

            ensure!(
                (1..=64).contains(&name.len())
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
                "invalid tool name"
            );

            ensure!(names.insert(name), "duplicate tool name: {name}");
        }

        Ok(Self { tools })
    }

    /// Asks each tool whether it takes part in a turn of the chat.
    pub async fn offer(&self, context: ToolContext) -> Offer {
        let mut offer = Offer::default();

        for tool in &self.tools {
            if let Availability::Offered { instructions } = tool.availability(context).await {
                offer.tools.push(tool.clone());
                offer.definitions.push(tool.definition().clone());
                offer.instructions.extend(instructions);
            }
        }

        offer
    }
}
