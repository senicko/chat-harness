mod completion;
mod event_stream;
mod llm_provider;

use self::llm_provider::ChatCompletions;

use crate::domain::{
    inference::{Provider, RemoteModels, Selection},
    llm::LlmProvider,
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
            selection.provider == Provider::Dmr,
        )))
    }
}
