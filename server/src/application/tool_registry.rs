use std::{collections::HashMap, sync::Arc};

use anyhow::ensure;

use crate::domain::tool::{Tool, ToolDefinition};

#[derive(Default)]
pub struct ToolRegistry {
    definitions: Vec<ToolDefinition>,
    tools: HashMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    /// Registers tools in advertisement order and rejects invalid or duplicate names.
    pub fn new(tools: Vec<Arc<dyn Tool>>) -> anyhow::Result<Self> {
        let mut registry = Self::default();

        for tool in tools {
            let definition = tool.definition().clone();
            let name = &definition.name;
            ensure!(
                (1..=64).contains(&name.len())
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
                "invalid tool name"
            );

            ensure!(
                registry.tools.insert(name.clone(), tool).is_none(),
                "duplicate tool name: {name}"
            );
            registry.definitions.push(definition);
        }

        Ok(registry)
    }

    /// Lists the definitions offered to the model for each round.
    pub fn definitions(&self) -> &[ToolDefinition] {
        &self.definitions
    }

    /// Resolves an exact public name within the advertised set.
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(Arc::as_ref)
    }
}
