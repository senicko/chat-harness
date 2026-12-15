use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use anyhow::Context;
use async_trait::async_trait;

use super::pdf_title;
use crate::domain::knowledge::{DocumentReader, lexical::Page};

/// Reads the text layer and metadata of local PDFs. Scanned pages without a text layer come back
/// empty.
pub struct PdfReader;

fn read_pages(path: &Path) -> anyhow::Result<Vec<Page>> {
    let document = pdf_oxide::PdfDocument::open(path).context("the PDF could not be opened")?;
    let count = document.page_count()?;
    let mut pages = Vec::with_capacity(count);

    for (index, number) in (0..count).zip(1..) {
        let text = match catch_unwind(AssertUnwindSafe(|| document.extract_text_lines(index))) {
            Ok(Ok(lines)) => lines
                .into_iter()
                .map(|line| line.text)
                .collect::<Vec<_>>()
                .join("\n"),
            Ok(Err(error)) => {
                tracing::warn!(
                    page = number,
                    "could not read the text of a PDF page: {error}"
                );
                String::new()
            }
            Err(_) => {
                tracing::warn!(page = number, "reading the text of a PDF page panicked");
                String::new()
            }
        };

        pages.push(Page { number, text });
    }

    Ok(pages)
}

#[async_trait]
impl DocumentReader for PdfReader {
    async fn pages(&self, path: &Path) -> anyhow::Result<Vec<Page>> {
        let path = PathBuf::from(path);

        tokio::task::spawn_blocking(move || read_pages(&path)).await?
    }

    async fn title(&self, path: &Path) -> anyhow::Result<Option<String>> {
        let path = PathBuf::from(path);

        tokio::task::spawn_blocking(move || pdf_title::read(&path)).await?
    }
}
