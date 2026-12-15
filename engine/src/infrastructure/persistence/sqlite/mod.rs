mod chats;
mod documents;
mod indexes;
mod inference;
mod lexical;
mod message_row;
mod messages;
mod subject;

use std::{collections::HashSet, path::Path};

use sqlx::{
    QueryBuilder, Sqlite, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};

use crate::domain::knowledge::DocumentId;

pub struct SqliteStore {
    pool: SqlitePool,
    /// Whether the sqlite-vector extension is loaded into every connection.
    vectors: bool,
}

impl SqliteStore {
    /// Opens the database without vector search.
    pub async fn open(path: &Path) -> anyhow::Result<Self> {
        Self::connect(options(path), false).await
    }

    /// Opens the database with vector search from the sqlite-vector extension at the path.
    pub async fn open_with_vectors(path: &Path, extension: &Path) -> anyhow::Result<Self> {
        let extension = extension
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("extension path is not valid UTF-8"))?
            .to_owned();

        // SAFETY: the extension is the sqlite-vector library shipped with the app.
        let options =
            unsafe { options(path).extension_with_entrypoint(extension, "sqlite3_vector_init") };

        Self::connect(options, true).await
    }

    async fn connect(options: SqliteConnectOptions, vectors: bool) -> anyhow::Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        sqlx::migrate!("../migrations").run(&pool).await?;

        Ok(Self { pool, vectors })
    }

    /// Returns the documents that a query selects, in the given order. The query ends in IN and
    /// selects document ids.
    async fn filter_documents(
        &self,
        select: &str,
        documents: &[DocumentId],
    ) -> anyhow::Result<Vec<DocumentId>> {
        let mut query = QueryBuilder::new(select);
        push_list(&mut query, documents.iter().copied());

        let found: HashSet<DocumentId> = query
            .build_query_scalar()
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .collect();

        Ok(documents
            .iter()
            .copied()
            .filter(|document| found.contains(document))
            .collect())
    }
}

fn options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
}

/// Appends a parenthesized list of bound values for an IN clause.
fn push_list<T>(query: &mut QueryBuilder<Sqlite>, values: impl IntoIterator<Item = T>)
where
    T: for<'t> sqlx::Encode<'t, Sqlite> + sqlx::Type<Sqlite>,
{
    query.push("(");

    let mut list = query.separated(", ");

    for value in values {
        list.push_bind(value);
    }

    query.push(")");
}
