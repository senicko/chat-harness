use serde_json::{Value, json};

use super::{
    Server,
    protocol::{Command, Request},
};
use crate::{
    application::inference::Endpoint,
    transport::wire::{ChatDto, MessageDto, ReplyAction},
};

impl Server {
    pub(super) async fn execute(&self, request: Request) -> anyhow::Result<Option<Value>> {
        let service = &self.chats;
        let settings = &self.inference;
        let value = match request.command {
            Command::ListChats {} => json!(
                service
                    .list_chats()
                    .await?
                    .into_iter()
                    .map(ChatDto::from)
                    .collect::<Vec<_>>()
            ),
            Command::CreateChat { title, revision } => {
                json!(ChatDto::from(service.create_chat(title, revision).await?))
            }
            Command::ListMessages { chat_id } => json!(
                service
                    .list_messages(chat_id)
                    .await?
                    .into_iter()
                    .map(MessageDto::from)
                    .collect::<Vec<_>>()
            ),
            Command::SendMessage {
                chat_id,
                content,
                client_request_id,
                revision,
            } => {
                let result = service
                    .send(chat_id, content, client_request_id, revision)
                    .await?;
                json!(MessageDto::from(result))
            }
            Command::StopReply { chat_id, reply_id } => {
                json!(ReplyAction::from(service.stop(chat_id, reply_id)))
            }
            Command::SendNow {
                chat_id,
                queued_id,
                expected_reply_id,
                revision,
            } => {
                let result = service
                    .send_now(chat_id, queued_id, expected_reply_id, revision)
                    .await?;
                json!(ReplyAction::from(result))
            }
            Command::GetInference { chat_id } => json!(settings.current(chat_id).await?),
            Command::AddEndpoint {
                provider,
                model,
                endpoint,
                key,
                make_default,
            } => json!(
                settings
                    .add(Endpoint {
                        provider,
                        model,
                        endpoint,
                        key,
                        make_default
                    })
                    .await?
            ),
            Command::UpdateEndpoint {
                revision,
                provider,
                model,
                endpoint,
                key,
            } => json!(
                settings
                    .update(
                        revision,
                        Endpoint {
                            provider,
                            model,
                            endpoint,
                            key,
                            make_default: false,
                        }
                    )
                    .await?
            ),
            Command::ListModels {} => json!(settings.library().await?),
            Command::ChooseModel {
                chat_id,
                expected,
                revision,
            } => json!(settings.choose(chat_id, expected, revision).await?),
            Command::HideModel { revision } => {
                settings.hide(revision).await?;
                json!({})
            }
            Command::InstallModel { model } => {
                settings.install(&model)?;
                json!({})
            }
            Command::CancelInstall { model } => {
                settings.cancel_install(&model)?;
                json!({})
            }
            Command::UninstallModel { model } => {
                settings.uninstall(&model)?;
                json!({})
            }
            Command::Subscribe {
                chat_id,
                reply_id,
                after,
                subscription_id,
            } => {
                let stream = service.events(chat_id, reply_id, after).await?;
                self.subscribe(&request.id, subscription_id, stream).await?;
                return Ok(None);
            }
            Command::Unsubscribe { subscription_id } => {
                self.subscriptions.lock().unwrap().remove(&subscription_id);
                json!({})
            }
        };
        Ok(Some(value))
    }
}
