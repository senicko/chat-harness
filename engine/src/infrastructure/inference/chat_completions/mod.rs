mod completion;
mod llm_provider;

pub(super) use self::llm_provider::ChatCompletions;

use crate::domain::{
    inference::llm::LlmProvider,
    inference::{RemoteModels, Selection},
};
use std::sync::Arc;

pub struct ChatCompletionsClient(pub reqwest::Client);

impl RemoteModels for ChatCompletionsClient {
    fn provider(
        &self,
        selection: &Selection,
        key: Option<String>,
    ) -> anyhow::Result<Arc<dyn LlmProvider>> {
        Ok(Arc::new(ChatCompletions::new(
            self.0.clone(),
            selection.endpoint.parse()?,
            selection.model.clone(),
            key,
        )))
    }
}
