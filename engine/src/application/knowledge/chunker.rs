use crate::domain::knowledge::lexical::{Chunk, Page, Pages};

/// Chunks grow to about this many bytes, roughly 300 tokens.
const TARGET_BYTES: usize = 1200;

/// Sentences longer than this are split at word boundaries.
const MAX_SENTENCE_BYTES: usize = 2000;

struct Sentence {
    page: u32,
    text: String,
}

/// Cuts page texts into chunks of whole sentences in reading order. A chunk may span pages and
/// records the pages it came from. Pages without text add nothing.
pub fn chunk_pages(pages: &[Page]) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let mut text = String::new();
    let mut first_page = 0;
    let mut last_page = 0;

    for sentence in pages.iter().flat_map(sentences) {
        if !text.is_empty() && text.len() + 1 + sentence.text.len() > TARGET_BYTES {
            chunks.push(chunk(chunks.len(), first_page, last_page, &mut text));
        }

        if text.is_empty() {
            first_page = sentence.page;
        } else {
            text.push(' ');
        }

        text.push_str(&sentence.text);
        last_page = sentence.page;
    }

    if !text.is_empty() {
        chunks.push(chunk(chunks.len(), first_page, last_page, &mut text));
    }

    chunks
}

fn chunk(ordinal: usize, first: u32, last: u32, text: &mut String) -> Chunk {
    Chunk {
        ordinal: ordinal as u32,
        pages: Pages { first, last },
        text: std::mem::take(text),
    }
}

/// Joins words hyphenated across lines and collapses all whitespace into single spaces.
fn clean(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        let hyphen = matches!(c, '-' | '\u{2010}' | '\u{00ad}');
        let after_letter = joined.chars().last().is_some_and(char::is_alphabetic);

        if hyphen && after_letter && chars.peek() == Some(&'\n') {
            let mut ahead = chars.clone();
            ahead.next();

            if ahead.next().is_some_and(char::is_lowercase) {
                chars.next();
                continue;
            }
        }

        joined.push(c);
    }

    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits a page into sentences, and overly long sentences into pieces of whole words.
fn sentences(page: &Page) -> Vec<Sentence> {
    let text = clean(&page.text);
    let mut found = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();

    while let Some((index, c)) = chars.next() {
        let ends = matches!(c, '.' | '!' | '?' | '…');

        if ends && chars.peek().is_some_and(|(_, next)| *next == ' ') {
            let end = index + c.len_utf8();
            found.extend(split_long(page.number, &text[start..end]));
            start = end + 1;
        }
    }

    found.extend(split_long(page.number, &text[start..]));

    found
}

fn split_long(page: u32, sentence: &str) -> Vec<Sentence> {
    let sentence = sentence.trim();
    let mut pieces = Vec::new();
    let mut piece = String::new();

    for word in sentence.split(' ').filter(|word| !word.is_empty()) {
        if !piece.is_empty() && piece.len() + 1 + word.len() > MAX_SENTENCE_BYTES {
            pieces.push(Sentence {
                page,
                text: std::mem::take(&mut piece),
            });
        }

        if !piece.is_empty() {
            piece.push(' ');
        }

        piece.push_str(&word[..floor_boundary(word, MAX_SENTENCE_BYTES)]);
    }

    if !piece.is_empty() {
        pieces.push(Sentence { page, text: piece });
    }

    pieces
}

fn floor_boundary(text: &str, limit: usize) -> usize {
    let mut end = text.len().min(limit);

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(number: u32, text: &str) -> Page {
        Page {
            number,
            text: text.into(),
        }
    }

    #[test]
    fn rejoins_hyphenated_words_and_collapses_whitespace() {
        assert_eq!(
            clean("extraction artifacts rep\u{2010}\nresenting   what\nthe LLM inter-\npreted"),
            "extraction artifacts representing what the LLM interpreted"
        );
        assert_eq!(clean("state-\nOf the art"), "state- Of the art");
    }

    #[test]
    fn short_pages_share_a_chunk_that_records_both_pages() {
        let chunks = chunk_pages(&[
            page(1, "First page ends here."),
            page(2, ""),
            page(3, "Third page starts."),
        ]);

        assert_eq!(
            chunks,
            vec![Chunk {
                ordinal: 0,
                pages: Pages { first: 1, last: 3 },
                text: "First page ends here. Third page starts.".into(),
            }]
        );
    }

    #[test]
    fn chunks_break_between_sentences_near_the_target_size() {
        let sentence = format!("{}.", "word ".repeat(50).trim());
        let text = vec![sentence.clone(); 12].join(" ");
        let chunks = chunk_pages(&[page(4, &text)]);

        assert!(chunks.len() > 1);

        for (ordinal, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.ordinal as usize, ordinal);
            assert!(chunk.text.len() <= TARGET_BYTES);
            assert!(chunk.text.ends_with('.'));
            assert_eq!(chunk.pages, Pages { first: 4, last: 4 });
        }

        let rejoined = chunks
            .iter()
            .map(|chunk| chunk.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(rejoined, text);
    }

    #[test]
    fn text_without_sentence_ends_is_cut_at_word_boundaries() {
        let text = "ząb ".repeat(2000);
        let chunks = chunk_pages(&[page(1, &text)]);

        assert!(chunks.len() > 1);
        assert!(
            chunks
                .iter()
                .all(|chunk| chunk.text.len() <= MAX_SENTENCE_BYTES)
        );
        assert!(chunks.iter().all(|chunk| !chunk.text.ends_with(' ')));
    }

    #[test]
    fn empty_documents_have_no_chunks() {
        assert!(chunk_pages(&[page(1, "  \n "), page(2, "")]).is_empty());
    }
}
