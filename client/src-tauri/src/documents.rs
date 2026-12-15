use std::{
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use tauri::ipc::Response;

fn failure(code: &str, message: &str) -> Value {
    json!({"code":code,"message":message})
}

fn invalid() -> Value {
    failure("invalid", "Only absolute paths to PDF files can be read.")
}

fn io_failure(error: io::Error) -> Value {
    match error.kind() {
        ErrorKind::NotFound => failure("notFound", "The file was moved or deleted."),
        _ => failure("unreadable", "Could not read the file."),
    }
}

/// Resolves links in an absolute path and fails unless it leads to a PDF file.
fn resolve_pdf(path: &Path) -> Result<PathBuf, Value> {
    if !path.is_absolute() {
        return Err(invalid());
    }

    let resolved = path.canonicalize().map_err(io_failure)?;
    let pdf = resolved
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));

    if !pdf || !resolved.is_file() {
        return Err(invalid());
    }

    Ok(resolved)
}

/// Reads a PDF after resolving links, so the file that is read is itself a PDF.
fn read(path: &Path) -> Result<Vec<u8>, Value> {
    std::fs::read(resolve_pdf(path)?).map_err(io_failure)
}

/// Returns the bytes of a PDF as a binary response. Fails with notFound when the file is gone
/// and with invalid when the path is relative or does not lead to a PDF file.
#[tauri::command]
pub async fn read_document(path: PathBuf) -> Result<Response, Value> {
    let bytes = tauri::async_runtime::spawn_blocking(move || read(&path))
        .await
        .map_err(|_| failure("unreadable", "Could not read the file."))??;

    Ok(Response::new(bytes))
}

/// Shows a PDF selected in Finder. Fails like read_document when the path does not lead to a PDF.
#[tauri::command]
pub async fn reveal_document(path: PathBuf) -> Result<(), Value> {
    let unavailable = || failure("unreadable", "Could not show the file in Finder.");

    tauri::async_runtime::spawn_blocking(move || {
        tauri_plugin_opener::reveal_item_in_dir(resolve_pdf(&path)?).map_err(|_| unavailable())
    })
    .await
    .map_err(|_| unavailable())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(result: Result<Vec<u8>, Value>) -> Value {
        result.unwrap_err()["code"].clone()
    }

    #[test]
    fn only_pdf_files_are_readable() {
        let dir = std::env::temp_dir().join(format!("chat-documents-{}", std::process::id()));

        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder.pdf")).unwrap();
        std::fs::write(dir.join("book.PDF"), b"%PDF").unwrap();
        std::fs::write(dir.join("secret.txt"), b"secret").unwrap();

        assert_eq!(read(&dir.join("book.PDF")).unwrap(), b"%PDF");
        assert_eq!(code(read(Path::new("books/a.pdf"))), "invalid");
        assert_eq!(code(read(&dir.join("secret.txt"))), "invalid");
        assert_eq!(code(read(&dir.join("folder.pdf"))), "invalid");
        assert_eq!(code(read(&dir.join("missing.pdf"))), "notFound");

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.join("secret.txt"), dir.join("link.pdf")).unwrap();

            assert_eq!(code(read(&dir.join("link.pdf"))), "invalid");
        }

        std::fs::remove_dir_all(dir).unwrap();
    }
}
