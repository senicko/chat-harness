mod common;

use std::{path::PathBuf, sync::Arc};

use common::{REVISION, store};
use engine::{
    application::knowledge::{AttachmentError, AttachmentService, ListedAttachment},
    domain::{
        chat::{Chat, ChatDeletion, ChatId, ChatRepository},
        knowledge::{AttachmentId, DocumentRepository, ReadingPosition},
    },
    infrastructure::{
        files::{LocalFiles, PdfReader},
        persistence::SqliteStore,
    },
};
use uuid::Uuid;

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("attachments-test-{}", Uuid::now_v7()));

        std::fs::create_dir_all(&path).unwrap();

        Self(path)
    }

    fn pdf(&self, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(name);

        std::fs::write(&path, format!("%PDF-1.7\n{body}")).unwrap();

        path
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn create_chat(store: &SqliteStore) -> ChatId {
    let chat = Chat {
        id: ChatId::now_v7(),
        title: "chat".into(),
    };

    store.create(&chat, REVISION).await.unwrap();

    chat.id
}

async fn setup() -> (Arc<SqliteStore>, AttachmentService) {
    let store = Arc::new(store().await);
    let service = AttachmentService::new(
        store.clone(),
        store.clone(),
        Arc::new(LocalFiles),
        Arc::new(PdfReader),
        store.clone(),
    );

    (store, service)
}

async fn document_count(store: &SqliteStore, chats: &[ChatId]) -> usize {
    let mut documents = Vec::new();

    for chat in chats {
        for attachment in store.list(*chat).await.unwrap() {
            documents.push(attachment.document.id);
        }
    }

    documents.sort();
    documents.dedup();
    documents.len()
}

fn names(listed: &[ListedAttachment]) -> Vec<&str> {
    listed
        .iter()
        .map(|listed| listed.attachment.document.name.as_str())
        .collect()
}

#[tokio::test]
async fn attaching_the_same_content_twice_keeps_one_attachment_at_the_new_path() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let first = service
        .attach(chat, dir.pdf("a.pdf", "same"))
        .await
        .unwrap();
    let second = service
        .attach(chat, dir.pdf("b.pdf", "same"))
        .await
        .unwrap();

    assert_eq!(first.attachment.id, second.attachment.id);
    assert_eq!(second.attachment.document.path, dir.0.join("b.pdf"));
    assert_eq!(names(&service.list(chat).await.unwrap()), ["b.pdf"]);
}

#[tokio::test]
async fn chats_share_a_document_and_list_their_own_attachments_in_order() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let first = create_chat(&store).await;
    let second = create_chat(&store).await;

    let shared = dir.pdf("shared.pdf", "shared");
    service.attach(first, shared.clone()).await.unwrap();
    service
        .attach(first, dir.pdf("own.pdf", "own"))
        .await
        .unwrap();
    let other = service.attach(second, shared).await.unwrap();

    assert_eq!(
        names(&service.list(first).await.unwrap()),
        ["shared.pdf", "own.pdf"]
    );
    assert_eq!(names(&service.list(second).await.unwrap()), ["shared.pdf"]);
    assert_eq!(document_count(&store, &[first, second]).await, 2);

    let moved = dir.0.join("moved.pdf");
    std::fs::rename(dir.0.join("shared.pdf"), &moved).unwrap();
    service
        .relink(second, other.attachment.id, moved, false)
        .await
        .unwrap();

    assert_eq!(
        names(&service.list(first).await.unwrap()),
        ["moved.pdf", "own.pdf"]
    );
}

#[tokio::test]
async fn detaching_removes_a_document_only_when_no_chat_uses_it() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let first = create_chat(&store).await;
    let second = create_chat(&store).await;

    let shared = dir.pdf("shared.pdf", "shared");
    let kept = service.attach(first, shared.clone()).await.unwrap();
    let dropped = service.attach(second, shared).await.unwrap();

    service.detach(second, dropped.attachment.id).await.unwrap();
    assert_eq!(document_count(&store, &[first, second]).await, 1);

    service.detach(first, kept.attachment.id).await.unwrap();
    assert!(store.list(first).await.unwrap().is_empty());

    let again = service
        .attach(second, dir.pdf("again.pdf", "shared"))
        .await
        .unwrap();
    assert_ne!(again.attachment.document.id, kept.attachment.document.id);

    assert!(matches!(
        service.detach(first, kept.attachment.id).await,
        Err(AttachmentError::AttachmentNotFound(_))
    ));
}

#[tokio::test]
async fn missing_files_list_as_unavailable() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let path = dir.pdf("book.pdf", "book");
    service.attach(chat, path.clone()).await.unwrap();
    std::fs::remove_file(path).unwrap();

    let listed = service.list(chat).await.unwrap();
    assert!(!listed[0].available);
}

#[tokio::test]
async fn only_absolute_paths_to_existing_pdfs_attach() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let text = dir.0.join("notes.pdf");
    std::fs::write(&text, "plain text").unwrap();

    assert!(matches!(
        service.attach(chat, text).await,
        Err(AttachmentError::NotPdf)
    ));
    assert!(matches!(
        service.attach(chat, dir.0.join("missing.pdf")).await,
        Err(AttachmentError::FileNotFound(_))
    ));
    assert!(matches!(
        service.attach(chat, PathBuf::from("relative.pdf")).await,
        Err(AttachmentError::InvalidPath)
    ));
    assert!(matches!(
        service
            .attach(ChatId::now_v7(), dir.pdf("a.pdf", "a"))
            .await,
        Err(AttachmentError::ChatNotFound(_))
    ));
}

#[tokio::test]
async fn relinking_to_different_content_needs_replace() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let original = service
        .attach(chat, dir.pdf("v1.pdf", "one"))
        .await
        .unwrap();
    let revision = dir.pdf("v2.pdf", "two");

    assert!(matches!(
        service
            .relink(chat, original.attachment.id, revision.clone(), false)
            .await,
        Err(AttachmentError::ContentMismatch)
    ));

    let replaced = service
        .relink(chat, original.attachment.id, revision, true)
        .await
        .unwrap();

    assert_eq!(replaced.attachment.id, original.attachment.id);
    assert_ne!(
        replaced.attachment.document.sha256,
        original.attachment.document.sha256
    );
    assert_eq!(document_count(&store, &[chat]).await, 1);
}

#[tokio::test]
async fn replacing_with_content_the_chat_already_has_merges_attachments() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let first = service.attach(chat, dir.pdf("a.pdf", "a")).await.unwrap();
    let second = service.attach(chat, dir.pdf("b.pdf", "b")).await.unwrap();

    let merged = service
        .relink(chat, second.attachment.id, dir.0.join("a.pdf"), true)
        .await
        .unwrap();

    assert_eq!(merged.attachment.id, first.attachment.id);
    assert_eq!(names(&service.list(chat).await.unwrap()), ["a.pdf"]);
    assert!(matches!(
        service
            .relink(chat, AttachmentId::now_v7(), dir.0.join("a.pdf"), true)
            .await,
        Err(AttachmentError::AttachmentNotFound(_))
    ));
}

#[tokio::test]
async fn deleting_a_chat_keeps_documents_other_chats_use() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let first = create_chat(&store).await;
    let second = create_chat(&store).await;

    let own = service
        .attach(first, dir.pdf("own.pdf", "own"))
        .await
        .unwrap();
    service
        .attach(first, dir.pdf("shared.pdf", "shared"))
        .await
        .unwrap();
    let shared = service
        .attach(second, dir.pdf("shared.pdf", "shared"))
        .await
        .unwrap();

    assert_eq!(
        ChatRepository::delete(&*store, first).await.unwrap(),
        ChatDeletion::Deleted
    );
    assert_eq!(names(&service.list(second).await.unwrap()), ["shared.pdf"]);
    assert_eq!(
        store.list(second).await.unwrap()[0].document.id,
        shared.attachment.document.id
    );

    let again = service
        .attach(second, dir.pdf("own.pdf", "own"))
        .await
        .unwrap();
    assert_ne!(again.attachment.document.id, own.attachment.document.id);
}

#[tokio::test]
async fn a_saved_reading_position_is_listed_in_every_chat_with_the_document() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let first = create_chat(&store).await;
    let second = create_chat(&store).await;

    let attachment = service
        .attach(first, dir.pdf("a.pdf", "same"))
        .await
        .unwrap();

    assert_eq!(attachment.reading_position, None);

    service
        .save_reading_position(first, attachment.attachment.id, 38, 0.25)
        .await
        .unwrap();
    service
        .save_reading_position(first, attachment.attachment.id, 40, 0.5)
        .await
        .unwrap();

    let other = service
        .attach(second, dir.pdf("b.pdf", "same"))
        .await
        .unwrap();
    let listed = service.list(first).await.unwrap();
    let position = ReadingPosition::new(40, 0.5);

    assert_eq!(listed[0].reading_position, position);
    assert_eq!(other.reading_position, position);
}

#[tokio::test]
async fn a_reading_position_off_the_page_is_refused() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;

    let attachment = service.attach(chat, dir.pdf("a.pdf", "x")).await.unwrap();
    let id = attachment.attachment.id;

    for (page, offset) in [(0, 0.0), (1, -0.1), (1, 1.5), (1, f64::NAN)] {
        assert!(matches!(
            service.save_reading_position(chat, id, page, offset).await,
            Err(AttachmentError::InvalidReadingPosition)
        ));
    }

    assert!(matches!(
        service
            .save_reading_position(chat, AttachmentId::now_v7(), 1, 0.0)
            .await,
        Err(AttachmentError::AttachmentNotFound(_))
    ));
}

#[tokio::test]
async fn the_reading_position_goes_with_its_document() {
    let dir = Directory::new();
    let (store, service) = setup().await;
    let chat = create_chat(&store).await;
    let path = dir.pdf("a.pdf", "x");

    let attachment = service.attach(chat, path.clone()).await.unwrap();

    service
        .save_reading_position(chat, attachment.attachment.id, 3, 0.0)
        .await
        .unwrap();
    service
        .detach(chat, attachment.attachment.id)
        .await
        .unwrap();

    let again = service.attach(chat, path).await.unwrap();

    assert_eq!(again.reading_position, None);
}
