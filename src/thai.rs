//! Thai cut into words (the analyzer `jotjam+nlpo3`): nlpO3's maximal-matching cutter with PyThaiNLP's word list and
//! the library's own Thai names and glossary words. Used only while indexing: a search cuts a Thai run by the
//! words the index already holds. The data is in `library/thai/` (see its README for where it is from).

use crate::base::has_thai;
use crate::text::{lower_str, norm, phrase, term_of};
use nlpo3::tokenizer::newmm::NewmmTokenizer;
use nlpo3::tokenizer::tokenizer_trait::Tokenizer;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const NAME: &str = "jotjam+nlpo3";
pub const VERSION: &str = "1";

const WORDS: &str = include_str!("../library/thai/words_th.txt");
const STOPWORDS: &str = include_str!("../library/thai/stopwords_th.txt");
const TRANSLIT: &str = include_str!("../library/thai/th_en_transliteration.tsv");

fn lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty())
}

pub struct ThaiWords {
    cutter: NewmmTokenizer,
    pub stopwords: HashSet<&'static str>,
    table: HashMap<String, Vec<String>>,
}

impl ThaiWords {
    /// The cutter, its dictionary PyThaiNLP's words and `extra` (the library's own Thai names and glossary words).
    pub fn new(extra: &[String]) -> ThaiWords {
        let mut words: Vec<String> = lines(WORDS).map(str::to_string).collect();
        words.extend(extra.iter().filter(|w| has_thai(w)).map(|w| norm(w)));
        let mut table: HashMap<String, Vec<String>> = HashMap::new();
        for line in lines(TRANSLIT).skip(1) {
            let mut cols = line.split('\t');
            if let (Some(th), Some(en)) = (cols.next(), cols.next()) {
                // ออร์เดอร์ → order: a loanword and its English spelling, without the spaces inside it
                table.entry(norm(th)).or_default().push(phrase(&en.replace(' ', "")));
            }
        }
        ThaiWords { cutter: NewmmTokenizer::from_word_list(words), stopwords: lines(STOPWORDS).collect(), table }
    }

    /// The Thai words of one run of Thai letters.
    pub fn cut_run(&self, run: &str) -> Vec<String> {
        self.cutter.segment(&norm(run), false, false).unwrap_or_default().into_iter().filter(|w| has_thai(w)).collect()
    }

    /// The Thai words of a text, in order.
    pub fn words(&self, text: &str) -> Vec<String> {
        let t = lower_str(&norm(text));
        let (mut out, mut run) = (Vec::new(), String::new());
        for c in t.chars().chain(std::iter::once(' ')) {
            if crate::base::is_thai(c) {
                run.push(c);
            } else if !run.is_empty() {
                out.extend(self.cut_run(&run));
                run.clear();
            }
        }
        out
    }

    /// (Thai, English) pairs of loanwords among the words, by the transliteration table.
    pub fn translit(&self, words: &[String]) -> Vec<(String, String)> {
        let once: BTreeSet<&String> = words.iter().collect();
        let mut out = Vec::new();
        for w in once {
            for e in self.table.get(w).into_iter().flatten() {
                if !term_of(e).is_empty() {
                    out.push((w.clone(), e.clone()));
                }
            }
        }
        out
    }
}
