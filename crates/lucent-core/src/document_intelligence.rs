//! Bounded, local analysis profiles for individual documents.
//!
//! Profiles capture vocabulary, bigrams and trigrams without retaining the
//! original document. Markdown analysis excludes fenced and inline code.

use std::{
    collections::{BTreeMap, HashMap},
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use crate::predictor::{adapt_case, tokens, Candidate};

const MAX_ANALYSIS_BYTES: usize = 8 * 1024 * 1024;
const MAX_PROFILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_PROFILE_WORDS: usize = 25_000;
const MAX_PROFILE_NGRAMS: usize = 50_000;
const MAX_ANALYSIS_TOKENS: usize = 1_000_000;
const MAX_WORD_LENGTH: usize = 48;
const PROFILE_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    Markdown,
    PlainText,
    SourceCode,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PhraseCount {
    context: Vec<String>,
    next: String,
    count: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AnalysisStats {
    pub words: usize,
    pub unique_words: usize,
    pub bigrams: usize,
    pub trigrams: usize,
    pub analyzed_bytes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentProfile {
    version: u8,
    kind: DocumentKind,
    fingerprint: u64,
    word_total: usize,
    analyzed_bytes: usize,
    words: BTreeMap<String, u32>,
    bigrams: Vec<PhraseCount>,
    trigrams: Vec<PhraseCount>,
}

fn fingerprint(text: &str) -> u64 {
    // Stable FNV-1a rather than DefaultHasher, whose algorithm is not a
    // persistence format and may change between Rust releases.
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn valid_word(word: &str) -> bool {
    word.len() <= MAX_WORD_LENGTH
        && word.chars().count() >= 2
        && word.chars().any(char::is_alphabetic)
        && !word.chars().any(char::is_control)
}

fn markdown_prose(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut fence: Option<char> = None;
    let mut front_matter = false;

    for (line_index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let marker = trimmed.chars().next();
        let bytes = trimmed.as_bytes();
        let is_fence = bytes.starts_with(&[96, 96, 96]) || trimmed.starts_with("~~~");

        if line_index == 0 && line.trim() == "---" {
            front_matter = true;
            continue;
        }
        if front_matter {
            if line.trim() == "---" || line.trim() == "..." {
                front_matter = false;
            }
            continue;
        }
        if let Some(active_fence) = fence {
            if is_fence && marker == Some(active_fence) {
                fence = None;
            }
            continue;
        }
        if is_fence {
            fence = marker;
            continue;
        }
        if line.starts_with("    ") || line.starts_with('\t') {
            continue;
        }

        output.push_str(&strip_markdown_syntax(line));
        output.push('\n');
    }

    output
}

fn strip_markdown_syntax(line: &str) -> String {
    let chars = line.chars().collect::<Vec<_>>();
    let mut output = String::with_capacity(line.len());
    let mut inline_code = false;
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];

        if ch == '\x60' {
            inline_code = !inline_code;
            index += 1;
            continue;
        }
        if inline_code {
            index += 1;
            continue;
        }
        if ch == ']' && chars.get(index + 1) == Some(&'(') {
            output.push(' ');
            index += 2;
            let mut depth = 1usize;
            while index < chars.len() && depth > 0 {
                match chars[index] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                index += 1;
            }
            continue;
        }
        if ch == '<' {
            while index < chars.len() && chars[index] != '>' {
                index += 1;
            }
            index = (index + 1).min(chars.len());
            output.push(' ');
            continue;
        }
        if matches!(ch, '#' | '*' | '_' | '~' | '>' | '[' | ']' | '!' | '|') {
            output.push(' ');
        } else {
            output.push(ch);
        }
        index += 1;
    }

    output
}

fn split_identifier(word: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let chars = word.char_indices().collect::<Vec<_>>();
    let mut start = 0usize;

    for index in 1..chars.len() {
        let previous = chars[index - 1].1;
        let current = chars[index].1;
        let next_is_lower = chars.get(index + 1)
            .map(|(_, ch)| ch.is_lowercase())
            .unwrap_or(false);
        let boundary = previous == '_' || previous == '-'
            || (previous.is_lowercase() && current.is_uppercase())
            || (previous.is_uppercase() && current.is_uppercase() && next_is_lower);
        if boundary {
            let end = chars[index].0;
            if end > start {
                let part = word[start..end].trim_matches(|ch| ch == '_' || ch == '-');
                if valid_word(part) {
                    parts.push(part.to_lowercase());
                }
            }
            start = end;
            if current == '_' || current == '-' {
                start += current.len_utf8();
            }
        }
    }

    let tail = word[start..].trim_matches(|ch| ch == '_' || ch == '-');
    if valid_word(tail) {
        parts.push(tail.to_lowercase());
    }
    parts
}

fn increment_word(counts: &mut HashMap<String, u32>, word: &str) {
    if !valid_word(word) {
        return;
    }
    let key = word.to_lowercase();
    if let Some(count) = counts.get_mut(&key) {
        *count = count.saturating_add(1);
    } else if counts.len() < MAX_PROFILE_WORDS {
        counts.insert(key, 1);
    }
}

fn increment_bigram(counts: &mut HashMap<(String, String), u32>, first: &str, next: &str) {
    if !valid_word(first) || !valid_word(next) {
        return;
    }
    let key = (first.to_lowercase(), next.to_lowercase());
    if let Some(count) = counts.get_mut(&key) {
        *count = count.saturating_add(1);
    } else if counts.len() < MAX_PROFILE_NGRAMS {
        counts.insert(key, 1);
    }
}

fn increment_trigram(
    counts: &mut HashMap<(String, String, String), u32>,
    first: &str,
    second: &str,
    next: &str,
) {
    if !valid_word(first) || !valid_word(second) || !valid_word(next) {
        return;
    }
    let key = (first.to_lowercase(), second.to_lowercase(), next.to_lowercase());
    if let Some(count) = counts.get_mut(&key) {
        *count = count.saturating_add(1);
    } else if counts.len() < MAX_PROFILE_NGRAMS {
        counts.insert(key, 1);
    }
}

fn bigram_entries(counts: HashMap<(String, String), u32>) -> Vec<PhraseCount> {
    let mut entries = counts.into_iter()
        .map(|((first, next), count)| PhraseCount {
            context: vec![first],
            next,
            count,
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| {
        right.count.cmp(&left.count)
            .then_with(|| left.context.cmp(&right.context))
            .then_with(|| left.next.cmp(&right.next))
    });
    entries.truncate(MAX_PROFILE_NGRAMS);
    entries
}

fn trigram_entries(counts: HashMap<(String, String, String), u32>) -> Vec<PhraseCount> {
    let mut entries = counts.into_iter()
        .map(|((first, second, next), count)| PhraseCount {
            context: vec![first, second],
            next,
            count,
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| {
        right.count.cmp(&left.count)
            .then_with(|| left.context.cmp(&right.context))
            .then_with(|| left.next.cmp(&right.next))
    });
    entries.truncate(MAX_PROFILE_NGRAMS);
    entries
}

impl DocumentProfile {
    /// Analyse one editable document. The original text is never retained.
    pub fn analyze(text: &str, kind: DocumentKind) -> io::Result<Self> {
        if text.len() > MAX_ANALYSIS_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "document exceeds the 8 MiB analysis limit",
            ));
        }

        let source = if kind == DocumentKind::Markdown {
            markdown_prose(text)
        } else {
            text.to_string()
        };

        let mut words = HashMap::<String, u32>::new();
        let mut bigrams = HashMap::<(String, String), u32>::new();
        let mut trigrams = HashMap::<(String, String, String), u32>::new();
        let mut word_total = 0usize;

        for line in source.lines() {
            let line_tokens = tokens(line)
                .filter(|word| valid_word(word))
                .map(str::to_string)
                .collect::<Vec<_>>();

            for (index, word) in line_tokens.iter().enumerate() {
                if word_total >= MAX_ANALYSIS_TOKENS {
                    break;
                }
                word_total += 1;
                increment_word(&mut words, word);
                if index >= 1 {
                    increment_bigram(&mut bigrams, &line_tokens[index - 1], word);
                }
                if index >= 2 {
                    increment_trigram(
                        &mut trigrams,
                        &line_tokens[index - 2],
                        &line_tokens[index - 1],
                        word,
                    );
                }
                if kind == DocumentKind::SourceCode {
                    for part in split_identifier(word) {
                        increment_word(&mut words, &part);
                    }
                }
            }
            if word_total >= MAX_ANALYSIS_TOKENS {
                break;
            }
        }

        let mut sorted_words = words.into_iter().collect::<Vec<_>>();
        sorted_words.sort_by(|left, right| {
            right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0))
        });
        sorted_words.truncate(MAX_PROFILE_WORDS);
        let words = sorted_words.into_iter().collect::<BTreeMap<_, _>>();

        Ok(Self {
            version: PROFILE_VERSION,
            kind,
            fingerprint: fingerprint(text),
            word_total,
            analyzed_bytes: text.len(),
            words,
            bigrams: bigram_entries(bigrams),
            trigrams: trigram_entries(trigrams),
        })
    }

    pub fn kind(&self) -> DocumentKind {
        self.kind
    }

    pub fn matches_content(&self, text: &str) -> bool {
        self.fingerprint == fingerprint(text)
    }

    pub fn stats(&self) -> AnalysisStats {
        AnalysisStats {
            words: self.word_total,
            unique_words: self.words.len(),
            bigrams: self.bigrams.len(),
            trigrams: self.trigrams.len(),
            analyzed_bytes: self.analyzed_bytes,
        }
    }

    pub fn complete(&self, prefix: &str, limit: usize) -> Vec<Candidate> {
        if limit == 0 || prefix.len() > MAX_WORD_LENGTH {
            return Vec::new();
        }
        let needle = prefix.to_lowercase();
        let mut candidates = self.words.iter()
            .filter(|(word, _)| word.starts_with(&needle) && word.len() > prefix.len())
            .map(|(word, score)| Candidate {
                text: adapt_case(word, prefix),
                score: *score,
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            right.score.cmp(&left.score).then_with(|| left.text.cmp(&right.text))
        });
        candidates.truncate(limit);
        candidates
    }

    /// Predict from the most recent one or two completed words.
    pub fn next_words(&self, context: &[&str], limit: usize) -> Vec<Candidate> {
        if limit == 0 || context.is_empty() {
            return Vec::new();
        }
        let normalized = context.iter().rev().take(2)
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>();
        let mut candidates = Vec::new();

        if normalized.len() >= 2 {
            let first = &normalized[1];
            let second = &normalized[0];
            candidates.extend(self.trigrams.iter()
                .filter(|entry| {
                    entry.context.len() == 2
                        && entry.context[0] == *first
                        && entry.context[1] == *second
                })
                .map(|entry| Candidate {
                    text: entry.next.clone(),
                    score: entry.count.saturating_mul(2),
                }));
        }

        if candidates.is_empty() {
            let previous = &normalized[0];
            candidates.extend(self.bigrams.iter()
                .filter(|entry| entry.context.first() == Some(previous))
                .map(|entry| Candidate {
                    text: entry.next.clone(),
                    score: entry.count,
                }));
        }

        candidates.sort_by(|left, right| {
            right.score.cmp(&left.score).then_with(|| left.text.cmp(&right.text))
        });
        candidates.truncate(limit);
        candidates
    }

    /// Suggest likely corrections from this document's vocabulary.
    /// This is advisory and never replaces text automatically.
    pub fn corrections(&self, word: &str, limit: usize) -> Vec<Candidate> {
        let needle = word.to_lowercase();
        let length = needle.chars().count();
        if limit == 0 || !(4..=MAX_WORD_LENGTH).contains(&length) {
            return Vec::new();
        }
        let maximum = if length >= 8 { 2 } else { 1 };
        let mut candidates = self.words.iter().filter_map(|(candidate, count)| {
            if candidate.chars().count().abs_diff(length) > maximum || candidate == &needle || *count < 2 {
                return None;
            }
            let distance = edit_distance_bounded(&needle, candidate, maximum)?;
            Some(Candidate {
                text: adapt_case(candidate, word),
                score: count.saturating_sub(distance as u32),
            })
        }).collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            right.score.cmp(&left.score).then_with(|| left.text.cmp(&right.text))
        });
        candidates.truncate(limit);
        candidates
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if bytes.len() as u64 > MAX_PROFILE_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "profile exceeds storage limit"));
        }
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "profile path has no parent directory")
        })?;
        std::fs::create_dir_all(parent)?;
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        temporary.write_all(&bytes)?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        if metadata.len() > MAX_PROFILE_BYTES {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let profile: Self = serde_json::from_slice(&bytes).ok()?;
        if profile.version != PROFILE_VERSION
            || profile.analyzed_bytes > MAX_ANALYSIS_BYTES
            || profile.words.len() > MAX_PROFILE_WORDS
            || profile.bigrams.len() > MAX_PROFILE_NGRAMS
            || profile.trigrams.len() > MAX_PROFILE_NGRAMS
            || profile.words.iter().any(|(word, count)| !valid_word(word) || *count == 0)
            || profile.bigrams.iter().any(|entry| {
                entry.context.len() != 1 || !valid_word(&entry.context[0])
                    || !valid_word(&entry.next) || entry.count == 0
            })
            || profile.trigrams.iter().any(|entry| {
                entry.context.len() != 2 || !valid_word(&entry.context[0])
                    || !valid_word(&entry.context[1]) || !valid_word(&entry.next)
                    || entry.count == 0
            })
        {
            return None;
        }
        Some(profile)
    }
}

fn edit_distance_bounded(left: &str, right: &str, maximum: usize) -> Option<usize> {
    let left = left.chars().collect::<Vec<_>>();
    let right = right.chars().collect::<Vec<_>>();
    if left.len().abs_diff(right.len()) > maximum {
        return None;
    }
    let mut previous = (0..=right.len()).collect::<Vec<_>>();
    let mut current = vec![0usize; right.len() + 1];
    for (row, left_char) in left.iter().enumerate() {
        current[0] = row + 1;
        let mut row_minimum = current[0];
        for (column, right_char) in right.iter().enumerate() {
            let substitution = previous[column] + if left_char != right_char { 1 } else { 0 };
            current[column + 1] = (previous[column + 1] + 1)
                .min(current[column] + 1)
                .min(substitution);
            row_minimum = row_minimum.min(current[column + 1]);
        }
        if row_minimum > maximum {
            return None;
        }
        std::mem::swap(&mut previous, &mut current);
    }
    let distance = previous[right.len()];
    if distance <= maximum { Some(distance) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_analysis_ignores_fenced_and_inline_code() {
        let text = "# Project Aurora\n\nProject Aurora uses **local analysis** for useful writing suggestions.\n\n~~~rust\nfn secret_identifier() {}\n~~~\n\nThe local analysis learns phrases from this document.\n";
        let profile = DocumentProfile::analyze(text, DocumentKind::Markdown).unwrap();
        assert!(!profile.words.contains_key("secret"));
        assert!(!profile.words.contains_key("identifier"));
        assert!(profile.words.contains_key("aurora"));
    }

    #[test]
    fn learns_repeated_words_and_two_word_context() {
        let text = "local analysis improves writing. local analysis improves suggestions. local analysis improves writing.";
        let profile = DocumentProfile::analyze(text, DocumentKind::PlainText).unwrap();
        let next = profile.next_words(&["local", "analysis"], 3);
        assert_eq!(next[0].text, "improves");
        assert!(next[0].score >= 4);
        assert!(profile.complete("wri", 3).iter().any(|item| item.text == "writing"));
    }

    #[test]
    fn source_code_analysis_splits_identifiers_for_vocabulary() {
        let profile = DocumentProfile::analyze(
            "fn calculateUserTotal() { let user_name = 42; }",
            DocumentKind::SourceCode,
        ).unwrap();
        assert!(profile.words.contains_key("calculateusertotal"));
        assert!(profile.words.contains_key("calculate"));
        assert!(profile.words.contains_key("user"));
        assert!(profile.words.contains_key("total"));
        assert!(profile.words.contains_key("name"));
    }

    #[test]
    fn spelling_corrections_are_ranked_and_advisory() {
        let text = "the project should provide useful suggestions. the project should provide useful results.";
        let profile = DocumentProfile::analyze(text, DocumentKind::PlainText).unwrap();
        assert_eq!(profile.corrections("projet", 3)[0].text, "project");
        assert!(profile.matches_content(text));
    }

    #[test]
    fn profile_round_trips_and_rejects_stale_content() {
        let root = std::env::temp_dir().join(format!("lucent-document-profile-{}", std::process::id()));
        let path = root.join("profile.json");
        let text = "# Notes\n\nThe document contains useful repeated language.";
        let profile = DocumentProfile::analyze(text, DocumentKind::Markdown).unwrap();
        profile.save(&path).unwrap();
        let loaded = DocumentProfile::load(&path).unwrap();
        assert!(loaded.matches_content(text));
        assert!(!loaded.matches_content("different content"));
        assert_eq!(loaded.kind(), DocumentKind::Markdown);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_documents_above_the_analysis_limit() {
        let text = "x".repeat(MAX_ANALYSIS_BYTES + 1);
        assert!(DocumentProfile::analyze(&text, DocumentKind::PlainText).is_err());
    }
}
