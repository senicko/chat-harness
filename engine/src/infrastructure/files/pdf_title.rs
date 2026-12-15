use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use anyhow::{Context, anyhow};
use pdf_oxide::{PdfDocument, object::Object, optional_content::decode_pdf_text_string};

const MAX_TITLE_CHARS: usize = 200;

/// Placeholder titles that authoring tools write instead of a real one.
const PLACEHOLDERS: [&str; 3] = ["untitled", "untitled document", "title"];

/// Prefixes that print drivers add in front of a file name.
const DRIVER_PREFIXES: [&str; 3] = [
    "Microsoft Word - ",
    "Microsoft PowerPoint - ",
    "Microsoft Excel - ",
];

/// Endings of titles that are file names rather than titles.
const FILE_ENDINGS: [&str; 9] = [
    ".pdf", ".doc", ".docx", ".tex", ".dvi", ".ps", ".odt", ".indd", ".rtf",
];

/// Reads the Title entry of the document information dictionary and drops placeholder titles.
pub(super) fn read(path: &Path) -> anyhow::Result<Option<String>> {
    catch_unwind(AssertUnwindSafe(|| read_title(path)))
        .map_err(|_| anyhow!("reading the PDF metadata panicked"))?
}

fn read_title(path: &Path) -> anyhow::Result<Option<String>> {
    let document = PdfDocument::open(path).context("the PDF could not be opened")?;
    let Some(info) = document
        .trailer()
        .as_dict()
        .and_then(|trailer| trailer.get("Info"))
    else {
        return Ok(None);
    };
    let info = document.resolve_object(info)?;

    let raw = match info.as_dict().and_then(|info| info.get("Title")) {
        Some(Object::String(bytes)) => bytes.clone(),
        Some(reference @ Object::Reference(_)) => match document.resolve_object(reference)? {
            Object::String(bytes) => bytes,
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };

    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();

    Ok(usable(&decode_pdf_text_string(&raw), stem))
}

/// Collapses whitespace and returns the title unless it is empty, garbled, a placeholder or a
/// file name.
fn usable(title: &str, file_stem: &str) -> Option<String> {
    if title
        .chars()
        .any(|c| c == char::REPLACEMENT_CHARACTER || (c.is_control() && !c.is_whitespace()))
    {
        return None;
    }

    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let lowercase = title.to_lowercase();

    let rejected = title.is_empty()
        || title.chars().count() > MAX_TITLE_CHARS
        || PLACEHOLDERS.contains(&lowercase.as_str())
        || DRIVER_PREFIXES
            .iter()
            .any(|prefix| title.starts_with(prefix))
        || FILE_ENDINGS
            .iter()
            .any(|ending| lowercase.ends_with(ending))
        || lowercase == file_stem.to_lowercase();

    (!rejected).then_some(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a one page PDF whose information dictionary holds the given title entry.
    fn pdf_with_info(info: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
            info.to_owned(),
        ];
        let mut pdf = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();

        for (number, object) in (1..).zip(&objects) {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{number} 0 obj\n{object}\nendobj\n").as_bytes());
        }

        let xref = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );

        for offset in offsets {
            pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }

        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );

        pdf
    }

    fn title_of(info: &str, file: &str) -> Option<String> {
        let dir = std::env::temp_dir().join(format!("pdf-title-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(file);
        std::fs::write(&path, pdf_with_info(info)).unwrap();

        let title = read(&path).unwrap();

        std::fs::remove_dir_all(dir).unwrap();

        title
    }

    #[test]
    fn titles_are_read_from_the_information_dictionary() {
        assert_eq!(
            title_of(
                "<< /Title (Designing  Data-Intensive\nApplications) >>",
                "ddia.pdf"
            )
            .as_deref(),
            Some("Designing Data-Intensive Applications")
        );
        assert_eq!(
            title_of("<< /Title <FEFF005A00FC0072006900630068> >>", "a.pdf").as_deref(),
            Some("Z\u{fc}rich")
        );
        assert_eq!(title_of("<< /Author (Someone) >>", "a.pdf"), None);
    }

    #[test]
    fn placeholder_titles_are_ignored() {
        assert_eq!(usable("Untitled", "report"), None);
        assert_eq!(usable("Microsoft Word - Report.docx", "report"), None);
        assert_eq!(usable("main.tex", "paper"), None);
        assert_eq!(usable("Report", "report"), None);
        assert_eq!(usable("   ", "report"), None);
        assert_eq!(usable("Bad\u{1}title", "report"), None);
        assert_eq!(
            usable("Distributed Systems", "ds").as_deref(),
            Some("Distributed Systems")
        );
    }
}
