//! Small, local word-frequency and next-word model adapted from Ferrite 0.2.0.
//!
//! The model is deliberately offline: it learns from text opened in LUCENT and
//! completed words typed by the user. It is bounded, stored in the user's
//! LUCENT data directory, and never sends text to a network service.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{self, Write},
    path::Path,
};

/// Maximum vocabulary size retained by the local model.
pub const MAX_WORDS: usize = 250_000;
/// Maximum number of ordered neighbouring-word pairs retained.
pub const MAX_PAIRS: usize = 1_000_000;
/// Tokens longer than this are ignored (hashes and encoded data are not useful vocabulary).
const MAX_WORD_LEN: usize = 32;
/// Reject model files larger than the maximum practical vocabulary/pair budget.
const MAX_MODEL_BYTES: u64 = 32 * 1024 * 1024;
const MODEL_MAGIC: &[u8; 8] = b"LUCWDS01";

#[derive(Debug)]
struct Word {
    text: Box<str>,
    count: u32,
}

/// A candidate and how often the model has seen it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub score: u32,
}

/// Bounded local word-frequency model.
///
/// The vocabulary is indexed case-insensitively while retaining the spelling
/// first encountered. Prefix lookup is indexed alphabetically; word pairs are
/// stored in a BTreeMap so followers can be queried by their first word.
#[derive(Debug, Default)]
pub struct Predictor {
    ids: HashMap<Box<str>, u32>,
    words: Vec<Word>,
    pairs: BTreeMap<u64, u32>,
    sorted: Vec<u32>,
    sorted_is_stale: bool,
}

fn pair_key(a: u32, b: u32) -> u64 {
    (u64::from(a) << 32) | u64::from(b)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Iterate Unicode-aware runs of letters, digits and underscores.
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let start = rest.find(is_word_char)?;
        rest = &rest[start..];
        let end = rest.find(|ch: char| !is_word_char(ch)).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        rest = tail;
        Some(word)
    })
}

fn is_word(token: &str) -> bool {
    token.len() <= MAX_WORD_LEN
        && token.chars().any(char::is_alphabetic)
        && !token.chars().any(char::is_control)
}

impl Predictor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn word_count(&self) -> usize {
        self.words.len()
    }

    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Forget the entire local vocabulary and all neighbouring-word counts.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Learn every valid token and its immediate predecessor from a document.
    pub fn learn(&mut self, text: &str) {
        let mut previous = None;
        for token in tokens(text).filter(|token| is_word(token)) {
            let Some(id) = self.intern(token) else {
                // A full vocabulary starts a fresh chain rather than joining
                // unrelated words through an unlearned token.
                previous = None;
                continue;
            };
            if let Some(before) = previous {
                self.count_pair(before, id);
            }
            previous = Some(id);
        }
    }

    /// Record a word just completed by typing, with its preceding word if known.
    pub fn learn_pair(&mut self, previous: Option<&str>, word: &str) {
        if !is_word(word) {
            return;
        }
        let Some(id) = self.intern(word) else {
            return;
        };
        if let Some(previous) = previous.filter(|value| is_word(value)) {
            if let Some(before) = self.lookup(previous) {
                self.count_pair(before, id);
            }
        }
    }

    fn intern(&mut self, token: &str) -> Option<u32> {
        let key = token.to_lowercase().into_boxed_str();
        if let Some(&id) = self.ids.get(&key) {
            self.words[id as usize].count = self.words[id as usize].count.saturating_add(1);
            return Some(id);
        }
        if self.words.len() >= MAX_WORDS {
            return None;
        }
        let id = self.words.len() as u32;
        self.words.push(Word {
            text: token.into(),
            count: 1,
        });
        self.ids.insert(key, id);
        self.sorted_is_stale = true;
        Some(id)
    }

    fn lookup(&self, word: &str) -> Option<u32> {
        self.ids.get(word.to_lowercase().as_str()).copied()
    }

    fn count_pair(&mut self, before: u32, after: u32) {
        let key = pair_key(before, after);
        if self.pairs.len() >= MAX_PAIRS && !self.pairs.contains_key(&key) {
            return;
        }
        let count = self.pairs.entry(key).or_insert(0);
        *count = count.saturating_add(1);
    }

    fn key_of(&self, id: u32) -> String {
        self.words[id as usize].text.to_lowercase()
    }

    fn rebuild_sorted(&mut self) {
        let mut keyed: Vec<(String, u32)> = (0..self.words.len() as u32)
            .map(|id| (self.key_of(id), id))
            .collect();
        keyed.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        self.sorted = keyed.into_iter().map(|(_, id)| id).collect();
        self.sorted_is_stale = false;
    }

    /// Find words beginning with prefix, most frequent first.
    /// The candidate spelling follows the capitalization of the user's prefix.
    pub fn complete(&mut self, prefix: &str, limit: usize) -> Vec<Candidate> {
        if limit == 0 || prefix.len() > MAX_WORD_LEN {
            return Vec::new();
        }
        if self.sorted_is_stale {
            self.rebuild_sorted();
        }
        let needle = prefix.to_lowercase();
        let start = self
            .sorted
            .partition_point(|&id| self.key_of(id).as_str() < needle.as_str());
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        for &id in &self.sorted[start..] {
            let key = self.key_of(id);
            if !key.starts_with(&needle) {
                break;
            }
            let word = &self.words[id as usize];
            if word.text.len() > prefix.len() {
                let text = adapt_case(&word.text, prefix);
                if seen.insert(text.clone()) {
                    found.push(Candidate {
                        text,
                        score: word.count,
                    });
                }
            }
        }
        found.sort_by_key(|candidate| std::cmp::Reverse(candidate.score));
        found.truncate(limit);
        found
    }

    /// Return the words most often following previous, most frequent first.
    pub fn next_words(&self, previous: &str, limit: usize) -> Vec<Candidate> {
        if limit == 0 {
            return Vec::new();
        }
        let Some(before) = self.lookup(previous) else {
            return Vec::new();
        };
        let start = pair_key(before, 0);
        let end = pair_key(before.saturating_add(1), 0);
        let mut found = self
            .pairs
            .range(start..end)
            .map(|(&key, &score)| {
                let id = (key & 0xffff_ffff) as u32;
                Candidate {
                    text: self.words[id as usize].text.to_string(),
                    score,
                }
            })
            .collect::<Vec<_>>();
        found.sort_by_key(|candidate| std::cmp::Reverse(candidate.score));
        found.truncate(limit);
        found
    }

    /// Save a compact model atomically. The temporary file is created beside
    /// the destination so replacement stays on the same volume.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut bytes = Vec::with_capacity(
            self.words.len().saturating_mul(16) + self.pairs.len().saturating_mul(12) + 16,
        );
        bytes.extend_from_slice(MODEL_MAGIC);
        bytes.extend_from_slice(&(self.words.len() as u32).to_le_bytes());
        for word in &self.words {
            let len = u8::try_from(word.text.len()).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "word exceeds model token limit")
            })?;
            bytes.push(len);
            bytes.extend_from_slice(word.text.as_bytes());
            bytes.extend_from_slice(&word.count.to_le_bytes());
        }
        bytes.extend_from_slice(&(self.pairs.len() as u32).to_le_bytes());
        for (&key, &count) in &self.pairs {
            bytes.extend_from_slice(&key.to_le_bytes());
            bytes.extend_from_slice(&count.to_le_bytes());
        }

        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "model path has no parent directory")
        })?;
        std::fs::create_dir_all(parent)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    /// Load a model written by this module. Invalid, truncated, oversized,
    /// or version-mismatched files are rejected and the caller can start fresh.
    pub fn load(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        if metadata.len() > MAX_MODEL_BYTES {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let mut reader = ModelReader::new(&bytes);
        if reader.take(8)? != MODEL_MAGIC {
            return None;
        }

        let word_count = reader.u32()? as usize;
        if word_count > MAX_WORDS {
            return None;
        }

        let mut model = Self::default();
        for _ in 0..word_count {
            let len = reader.u8()? as usize;
            if len == 0 || len > MAX_WORD_LEN {
                return None;
            }
            let text = std::str::from_utf8(reader.take(len)?).ok()?;
            if !is_word(text) || model.ids.contains_key(text.to_lowercase().as_str()) {
                return None;
            }
            let count = reader.u32()?;
            if count == 0 {
                return None;
            }
            let id = model.words.len() as u32;
            model.words.push(Word {
                text: text.into(),
                count,
            });
            model.ids.insert(text.to_lowercase().into_boxed_str(), id);
        }

        let pair_count = reader.u32()? as usize;
        if pair_count > MAX_PAIRS {
            return None;
        }
        for _ in 0..pair_count {
            let key = reader.u64()?;
            let count = reader.u32()?;
            let before = (key >> 32) as usize;
            let after = (key & 0xffff_ffff) as usize;
            if before >= model.words.len() || after >= model.words.len() || count == 0 {
                return None;
            }
            if model.pairs.insert(key, count).is_some() {
                return None;
            }
        }
        if !reader.is_at_end() {
            return None;
        }
        model.sorted_is_stale = true;
        Some(model)
    }
}

struct ModelReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ModelReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.offset.checked_add(len)?;
        let result = self.bytes.get(self.offset..end)?;
        self.offset = end;
        Some(result)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(*self.take(1)?.first()?)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    fn is_at_end(&self) -> bool {
        self.offset == self.bytes.len()
    }
}

/// Adapt the candidate's first letter to the capitalization of its prefix:
/// Sea → Search, SEARCH → SEARCH, sea → search.
pub fn adapt_case(word: &str, prefix: &str) -> String {
    let letters = prefix.chars().filter(|ch| ch.is_alphabetic()).collect::<Vec<_>>();
    if letters.len() >= 2 && letters.iter().all(|ch| ch.is_uppercase()) {
        return word.to_uppercase();
    }
    let mut chars = word.chars();
    match (chars.next(), prefix.chars().next()) {
        (Some(first), Some(prefix_first)) if prefix_first.is_uppercase() => {
            first.to_uppercase().collect::<String>() + chars.as_str()
        }
        (Some(first), Some(prefix_first)) if prefix_first.is_lowercase() => {
            first.to_lowercase().collect::<String>() + chars.as_str()
        }
        _ => word.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unicode_aware_runs() {
        let actual = tokens("let x1 = foo_bar(2); héllo 世界").collect::<Vec<_>>();
        assert_eq!(actual, ["let", "x1", "foo_bar", "2", "héllo", "世界"]);
        assert_eq!(tokens(",,,,").count(), 0);
    }

    #[test]
    fn learns_and_ranks_following_words() {
        let mut model = Predictor::new();
        for _ in 0..3 {
            model.learn("thank you very much. thank you for reading.");
        }
        model.learn("In order to see, one must look. Thank you again.");
        let next = model.next_words("thank", 3);
        assert_eq!(next[0].text, "you");
        assert_eq!(next[0].score, 7);
        assert_eq!(model.next_words("THANK", 2).len(), 1);
        assert!(model.next_words("missing", 3).is_empty());
    }

    #[test]
    fn completes_prefixes_with_frequency_and_case() {
        let mut model = Predictor::new();
        model.learn("search searching researched search. The SEARCH is over.");
        let complete = model.complete("sear", 5);
        assert_eq!(
            complete.iter().map(|candidate| candidate.text.as_str()).collect::<Vec<_>>(),
            ["search", "searching"]
        );
        assert_eq!(complete[0].score, 3);
        assert_eq!(model.complete("Sear", 5)[0].text, "Search");
        assert_eq!(model.complete("SEAR", 5)[0].text, "SEARCH");
        assert!(model.complete("searching", 5).is_empty());
        assert_eq!(model.complete("", 5).len(), 5);
    }

    #[test]
    fn learns_words_finished_during_typing() {
        let mut model = Predictor::new();
        model.learn("to be or not to be");
        model.learn_pair(Some("not"), "to");
        assert_eq!(model.next_words("not", 1)[0].text, "to");
        model.learn_pair(None, "alone");
        assert_eq!(model.complete("alo", 1)[0].text, "alone");
        model.learn_pair(Some("x"), "42");
        assert!(model.complete("4", 5).is_empty());
        assert!(model.complete(&"a".repeat(40), 5).is_empty());
    }

    #[test]
    fn model_round_trips_and_rejects_damaged_files() {
        let root = std::env::temp_dir().join(format!("lucent-predictor-{}", std::process::id()));
        let path = root.join("nested").join("word-model.bin");
        let mut model = Predictor::new();
        model.learn("the quick brown fox jumps over the lazy dog");
        model.save(&path).unwrap();

        let mut loaded = Predictor::load(&path).expect("model should load");
        assert_eq!(loaded.word_count(), model.word_count());
        assert_eq!(loaded.pair_count(), model.pair_count());
        assert_eq!(loaded.next_words("quick", 1)[0].text, "brown");
        assert_eq!(loaded.complete("ju", 1)[0].text, "jumps");
        loaded.learn("the quick fox. the quick fox.");
        assert_eq!(loaded.next_words("quick", 1)[0].text, "fox");
        loaded.save(&path).unwrap();

        std::fs::write(root.join("bad.bin"), b"not a model").unwrap();
        assert!(Predictor::load(&root.join("bad.bin")).is_none());
        std::fs::write(root.join("short.bin"), b"LUCWDS01\x01").unwrap();
        assert!(Predictor::load(&root.join("short.bin")).is_none());

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn clearing_removes_vocabulary_and_pair_history() {
        let mut model = Predictor::new();
        model.learn("the quick brown fox");
        assert!(!model.is_empty());
        assert!(!model.next_words("quick", 1).is_empty());
        model.clear();
        assert!(model.is_empty());
        assert_eq!(model.word_count(), 0);
        assert_eq!(model.pair_count(), 0);
        assert!(model.complete("qu", 5).is_empty());
        assert!(model.next_words("quick", 5).is_empty());
    }

    #[test]
    fn vocabulary_stays_bounded() {
        let mut model = Predictor::new();
        for index in 0..=(MAX_WORDS as u32) {
            model.learn(&format!("word{index} next{index}"));
            if model.word_count() == MAX_WORDS {
                break;
            }
        }
        assert_eq!(model.word_count(), MAX_WORDS);
    }
}
