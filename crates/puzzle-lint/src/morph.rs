//! Morphological analysis with `vibrato`, shaped like the output of kuromoji
//! (through `kuromojin`), which textlint's rules are written against.
//!
//! The dictionary is a `vibrato`-compiled IPADIC (`system.dic`, optionally
//! compressed with zstd, as the project distributes it). Its feature columns
//! are the ones kuromoji reads: part of speech, three detail levels,
//! conjugation type and form, base form, reading and pronunciation.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use vibrato::tokenizer::worker::Worker;
use vibrato::{Dictionary, Tokenizer};

/// One morpheme, with kuromoji's field names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub surface_form: String,
    pub pos: String,
    pub pos_detail_1: String,
    pub pos_detail_2: String,
    pub pos_detail_3: String,
    pub conjugated_type: String,
    pub conjugated_form: String,
    pub basic_form: String,
    /// `None` for a word that is not in the dictionary.
    pub reading: Option<String>,
    pub pronunciation: Option<String>,
    /// 1-based position in characters (a surrogate pair counts as one), like
    /// kuromoji's `word_position`.
    pub word_position: usize,
}

impl Token {
    /// A kuromoji field by name, for dictionary patterns.
    pub(crate) fn field(&self, name: &str) -> Option<&str> {
        Some(match name {
            "surface_form" => &self.surface_form,
            "pos" => &self.pos,
            "pos_detail_1" => &self.pos_detail_1,
            "pos_detail_2" => &self.pos_detail_2,
            "pos_detail_3" => &self.pos_detail_3,
            "conjugated_type" => &self.conjugated_type,
            "conjugated_form" => &self.conjugated_form,
            "basic_form" => &self.basic_form,
            "reading" => self.reading.as_deref()?,
            "pronunciation" => self.pronunciation.as_deref()?,
            _ => return None,
        })
    }
}

/// Loads a compiled dictionary and builds the analyzer. A dictionary that was
/// loaded before and has not changed on disk is shared.
pub(crate) fn load_tokenizer(path: &Path) -> Result<Arc<Tokenizer>, String> {
    type Key = (PathBuf, Option<SystemTime>, u64);
    static CACHE: Mutex<Vec<(Key, Arc<Tokenizer>)>> = Mutex::new(Vec::new());
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("cannot read the dictionary {}: {e}", path.display()))?;
    let key: Key = (path.to_path_buf(), meta.modified().ok(), meta.len());
    if let Some((_, found)) = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|(k, _)| *k == key)
    {
        return Ok(found.clone());
    }
    let tokenizer = Arc::new(read_tokenizer(path)?);
    CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push((key, tokenizer.clone()));
    Ok(tokenizer)
}

fn read_tokenizer(path: &Path) -> Result<Tokenizer, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| format!("cannot read the dictionary {}: {e}", path.display()))?;
    let mut magic = [0u8; 4];
    let read = file
        .read(&mut magic)
        .map_err(|e| format!("cannot read the dictionary {}: {e}", path.display()))?;
    drop(file);
    let file = std::fs::File::open(path)
        .map_err(|e| format!("cannot read the dictionary {}: {e}", path.display()))?;
    let dictionary = if read == 4 && magic == [0x28, 0xb5, 0x2f, 0xfd] {
        let mut decoder = ruzstd::decoding::StreamingDecoder::new(file)
            .map_err(|e| format!("invalid zstd dictionary {}: {e}", path.display()))?;
        Dictionary::read(&mut decoder)
    } else {
        Dictionary::read(std::io::BufReader::new(file))
    }
    .map_err(|e| {
        format!(
            "{} is not a vibrato dictionary ({e}); compile one with `vibrato compile`",
            path.display()
        )
    })?;
    Ok(Tokenizer::new(dictionary))
}

/// An analyzer for one file: it remembers the texts it has analyzed, as
/// several rules analyze the same sentence.
pub(crate) struct Morph<'t> {
    worker: RefCell<Worker<'t>>,
    cache: RefCell<HashMap<String, Rc<Vec<Token>>>>,
}

impl<'t> Morph<'t> {
    pub(crate) fn new(tokenizer: &'t Tokenizer) -> Self {
        Self {
            worker: RefCell::new(tokenizer.new_worker()),
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// kuromojin's `tokenize`, which analyzes the whole text as one piece
    /// (`tokenizeForSentence` of kuromoji.js). `word_position` counts
    /// characters.
    pub(crate) fn tokenize(&self, text: &str) -> Rc<Vec<Token>> {
        if let Some(found) = self.cache.borrow().get(text) {
            return found.clone();
        }
        let tokens = Rc::new(self.analyze(text));
        self.cache
            .borrow_mut()
            .insert(text.to_string(), tokens.clone());
        tokens
    }

    fn analyze(&self, text: &str) -> Vec<Token> {
        let mut worker = self.worker.borrow_mut();
        worker.reset_sentence(text);
        worker.tokenize();
        (0..worker.num_tokens())
            .map(|i| {
                let t = worker.token(i);
                let mut cols = t.feature().split(',');
                let mut next = || cols.next().unwrap_or("*").to_string();
                let pos = next();
                let pos_detail_1 = next();
                let pos_detail_2 = next();
                let pos_detail_3 = next();
                let conjugated_type = next();
                let conjugated_form = next();
                let basic_form = next();
                let reading = cols.next().map(str::to_string);
                let pronunciation = cols.next().map(str::to_string);
                Token {
                    surface_form: t.surface().to_string(),
                    pos,
                    pos_detail_1,
                    pos_detail_2,
                    pos_detail_3,
                    conjugated_type,
                    conjugated_form,
                    basic_form,
                    reading,
                    pronunciation,
                    word_position: t.range_char().start + 1,
                }
            })
            .collect()
    }
}
