use serde::Serialize;
use serde_json::{Value, json};

use super::{
    Server,
    protocol::{Command, Request},
};
use crate::{
    application::inference::ConnectionEdit,
    transport::wire::{
        ArchivedChatDto, AttachmentDto, ChatDto, ConnectionDto, ContextSizeDto, ContextTokens,
        IndexDto, LibraryItemDto, MessageDto, ReplyAction, SelectionDto, ThinkingDto,
    },
};

/// Encodes each item as the transfer object D.
fn listed<D: Serialize>(items: Vec<impl Into<D>>) -> Value {
    json!(items.into_iter().map(Into::into).collect::<Vec<D>>())
}

/// The result of a command that answers with nothing.
fn empty((): ()) -> Value {
    json!({})
}

impl Server {
    /// Runs one request and returns its result, or None when the request answers by itself.
    pub(super) async fn execute(&self, request: Request) -> anyhow::Result<Option<Value>> {
        let chats = &self.services.chats;
        let inference = &self.services.inference;
        let attachments = &self.services.attachments;

        let value = match request.command {
            Command::ListChats {} => listed::<ChatDto>(chats.list_chats().await?),
            Command::ListArchivedChats {} => {
                listed::<ArchivedChatDto>(chats.list_archived_chats().await?)
            }
            Command::ArchiveChat { chat_id } => empty(chats.archive_chat(chat_id).await?),
            Command::RestoreChat { chat_id } => empty(chats.restore_chat(chat_id).await?),
            Command::DeleteChat { chat_id } => empty(chats.delete_chat(chat_id).await?),
            Command::CreateChat { title, revision } => {
                json!(ChatDto::from(chats.create_chat(title, revision).await?))
            }
            Command::ListMessages { chat_id } => {
                listed::<MessageDto>(chats.list_messages(chat_id).await?)
            }
            Command::SendMessage {
                chat_id,
                content,
                client_request_id,
                revision,
            } => {
                let result = chats
                    .send(chat_id, content, client_request_id, revision)
                    .await?;

                json!(MessageDto::from(result))
            }
            Command::StopReply { chat_id, reply_id } => {
                json!(ReplyAction::from(chats.stop(chat_id, reply_id)))
            }
            Command::SendNow {
                chat_id,
                queued_id,
                expected_reply_id,
                revision,
            } => {
                let result = chats
                    .send_now(chat_id, queued_id, expected_reply_id, revision)
                    .await?;

                json!(ReplyAction::from(result))
            }
            Command::GetInference { chat_id } => {
                json!(SelectionDto::from(inference.current(chat_id).await?))
            }
            Command::ListConnections {} => listed::<ConnectionDto>(inference.connections().await?),
            Command::AddConnection {
                provider,
                endpoint,
                key,
            } => json!(ConnectionDto::from(
                inference
                    .add_connection(ConnectionEdit {
                        provider: provider.into(),
                        endpoint,
                        key,
                    })
                    .await?
            )),
            Command::UpdateConnection {
                id,
                provider,
                endpoint,
                key,
            } => json!(ConnectionDto::from(
                inference
                    .update_connection(
                        id,
                        ConnectionEdit {
                            provider: provider.into(),
                            endpoint,
                            key,
                        }
                    )
                    .await?
            )),
            Command::RemoveConnection { id } => empty(inference.remove_connection(id).await?),
            Command::AddModel {
                connection_id,
                model,
            } => json!(SelectionDto::from(
                inference.add_model(connection_id, &model).await?
            )),
            Command::ListModels {} => listed::<LibraryItemDto>(inference.library().await?),
            Command::ChooseModel {
                chat_id,
                expected,
                revision,
            } => json!(SelectionDto::from(
                inference.choose(chat_id, expected, revision).await?
            )),
            Command::GetThinking {} => json!(ThinkingDto::from(inference.thinking().await?)),
            Command::SetThinking { level } => {
                json!(ThinkingDto::from(
                    inference.set_thinking(level.into()).await?
                ))
            }
            Command::GetContextSize {} => {
                json!(ContextSizeDto::from(inference.context_size().await?))
            }
            Command::SetContextSize {
                tokens: ContextTokens(size),
            } => json!(ContextSizeDto::from(
                inference.set_context_size(size).await?
            )),
            Command::GetExtractionModel {} => {
                json!(SelectionDto::from(inference.extraction().await?))
            }
            Command::ChooseExtractionModel { revision } => {
                json!(SelectionDto::from(
                    inference.choose_extraction(revision).await?
                ))
            }
            Command::HideModel { revision } => empty(inference.unlist_model(revision).await?),
            Command::InstallModel { model } => empty(inference.install(&model).await?),
            Command::PauseModel { model } => empty(inference.pause(&model).await?),
            Command::UninstallModel { model } => empty(inference.uninstall(&model).await?),
            Command::PinModel { revision, pinned } => {
                empty(inference.set_pinned(revision, pinned).await?)
            }
            Command::ListAttachments { chat_id } => {
                listed::<AttachmentDto>(attachments.list(chat_id).await?)
            }
            Command::AttachDocument { chat_id, path } => {
                json!(AttachmentDto::from(
                    attachments.attach(chat_id, path).await?
                ))
            }
            Command::RelinkAttachment {
                chat_id,
                attachment_id,
                path,
                replace,
            } => json!(AttachmentDto::from(
                attachments
                    .relink(chat_id, attachment_id, path, replace)
                    .await?
            )),
            Command::DetachAttachment {
                chat_id,
                attachment_id,
            } => empty(attachments.detach(chat_id, attachment_id).await?),
            Command::SaveReadingPosition {
                chat_id,
                attachment_id,
                page,
                offset,
            } => empty(
                attachments
                    .save_reading_position(chat_id, attachment_id, page, offset)
                    .await?,
            ),
            Command::IndexDocument {
                chat_id,
                attachment_id,
            } => json!(IndexDto::from(
                self.services.indexing.index(chat_id, attachment_id).await?
            )),
            Command::Subscribe {
                chat_id,
                reply_id,
                after,
                subscription_id,
            } => {
                let stream = chats.events(chat_id, reply_id, after).await?;

                self.subscribe(&request.id, subscription_id, stream).await?;

                return Ok(None);
            }
            Command::Unsubscribe { subscription_id } => {
                self.subscriptions.lock().remove(&subscription_id);

                json!({})
            }
        };

        Ok(Some(value))
    }
}
