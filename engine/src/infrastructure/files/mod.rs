mod pdf_reader;
mod pdf_title;

pub use pdf_reader::PdfReader;

use std::{
    fs::File,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use sha2::{Digest, Sha256};

use crate::domain::knowledge::{DocumentFiles, Fingerprint};

const CHUNK: usize = 64 * 1024;

/// The PDF header may follow up to this many bytes of leading junk.
const HEADER_WINDOW: usize = 1024;

/// Reads documents from the local file system.
pub struct LocalFiles;

fn fingerprint(path: &Path) -> anyhow::Result<Option<Fingerprint>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };

    if !file.metadata()?.is_file() {
        return Ok(None);
    }

    let mut digest = Sha256::new();
    let mut head = Vec::with_capacity(HEADER_WINDOW);
    let mut buffer = vec![0; CHUNK];
    let mut size = 0;

    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }

        let chunk = &buffer[..read];

        if head.len() < HEADER_WINDOW {
            let missing = HEADER_WINDOW - head.len();
            head.extend_from_slice(&chunk[..read.min(missing)]);
        }

        digest.update(chunk);
        size += read as u64;
    }

    Ok(Some(Fingerprint {
        sha256: digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
        size,
        pdf: head.windows(5).any(|window| window == b"%PDF-"),
    }))
}

#[async_trait]
impl DocumentFiles for LocalFiles {
    async fn fingerprint(&self, path: &Path) -> anyhow::Result<Option<Fingerprint>> {
        let path = PathBuf::from(path);

        tokio::task::spawn_blocking(move || fingerprint(&path)).await?
    }

    async fn is_available(&self, path: &Path) -> bool {
        tokio::fs::metadata(path)
            .await
            .is_ok_and(|metadata| metadata.is_file())
    }
}
