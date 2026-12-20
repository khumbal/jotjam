//! How text becomes terms: normalising, stemming, Thai pieces, glossary lines, mined pairs, ticket ids.
//! Every function here gives what `kb/text.py` gives for the same text: the two write the same index.

use crate::base::{has_thai, is_thai};
use crate::py;
use regex::Regex;
use std::sync::LazyLock;

/// Python's `\w`: a letter, a number or `_` (a combining mark is none, which Rust's `\w` would take).
const W: &str = r"\p{L}\p{N}_";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap()
}

/// A pattern with a look-around or a back-reference, by fancy_regex, with no limit on its backtracking. Python's `re`
/// has none; at fancy_regex's own (a million steps) a search fails on a note of a megabyte, where the Python kb
/// answers — and a `find_iter` that fails gives the same failure again without end.
pub fn fancy(pattern: &str) -> fancy_regex::Regex {
    fancy_regex::RegexBuilder::new(pattern).backtrack_limit(usize::MAX).build().unwrap()
}

// --- words

fn is_word_start(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || is_thai(c)
}

fn is_word_char(c: char) -> bool {
    is_word_start(c) || c == '.' || c == '-'
}

fn is_latin(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}

/// A light English stem, so retries / retrying / retry meet; short words and non-letters stay as they are.
pub fn stem(w: &str) -> String {
    if w.len() <= 4 || !w.bytes().all(|b| b.is_ascii_alphabetic()) {
        return w.to_string();
    }
    let mut s = w.to_string();
    for (end, put) in [("ies", "y"), ("ied", "y"), ("sses", "ss"), ("ing", ""), ("ed", ""), ("es", ""), ("s", "")] {
        if s.ends_with(end)
            && s.len() - end.len() >= 3
            && !(end == "s" && (s.ends_with("ss") || s.ends_with("us") || s.ends_with("is")))
            && !(end == "ed" && s.ends_with("eed"))
        {
            s.truncate(s.len() - end.len());
            s.push_str(put);
            break;
        }
    }
    if s.ends_with('e') && s.len() > 4 {
        s.pop();
    }
    s
}

/// Thai typed many ways reads one way: no zero-width or soft-hyphen marks, ํา as ำ, เเ as แ, a tone mark after the
/// vowel above it, no doubled marks.
pub fn norm(text: &str) -> String {
    if !text.chars().any(|c| is_thai(c) || matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{ad}')) {
        return text.to_string();
    }
    let a: Vec<char> = text.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{ad}')).collect();
    // ํา → ำ, then เเ → แ, each left to right without overlap
    let mut b = Vec::with_capacity(a.len());
    let mut i = 0;
    while i < a.len() {
        if a[i] == '\u{0e4d}' && a.get(i + 1) == Some(&'\u{0e32}') {
            b.push('\u{0e33}');
            i += 2;
        } else {
            b.push(a[i]);
            i += 1;
        }
    }
    let mut c = Vec::with_capacity(b.len());
    i = 0;
    while i < b.len() {
        if b[i] == '\u{0e40}' && b.get(i + 1) == Some(&'\u{0e40}') {
            c.push('\u{0e41}');
            i += 2;
        } else {
            c.push(b[i]);
            i += 1;
        }
    }
    // a tone mark typed before the vowel above it
    let mut d = Vec::with_capacity(c.len());
    i = 0;
    while i < c.len() {
        if matches!(c[i], '\u{0e48}'..='\u{0e4b}')
            && c.get(i + 1).is_some_and(|x| matches!(x, '\u{0e31}' | '\u{0e34}'..='\u{0e37}' | '\u{0e47}'))
        {
            d.push(c[i + 1]);
            d.push(c[i]);
            i += 2;
        } else {
            d.push(c[i]);
            i += 1;
        }
    }
    // a doubled mark is one
    let mut out = String::with_capacity(text.len());
    i = 0;
    while i < d.len() {
        out.push(d[i]);
        if matches!(d[i], '\u{0e31}'..='\u{0e3a}' | '\u{0e47}'..='\u{0e4e}') && d.get(i + 1) == Some(&d[i]) {
            let mark = d[i];
            while d.get(i + 1) == Some(&mark) {
                i += 1;
            }
        }
        i += 1;
    }
    out
}

fn lower(text: &str) -> String {
    if text.is_ascii() { text.to_ascii_lowercase() } else { text.to_lowercase() }
}

/// The text's units: one English word (and its parts) or one Thai run, each a list of terms — handed to `each`.
fn each_unit(text: &str, mut each: impl FnMut(Vec<String>)) {
    let t = lower(&norm(text));
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_word_start(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_word_char(chars[i]) {
            i += 1;
        }
        let w = &chars[start..i];
        // every Thai run first, as its three-letter pieces
        let mut j = 0;
        while j < w.len() {
            if is_thai(w[j]) {
                let a = j;
                while j < w.len() && is_thai(w[j]) {
                    j += 1;
                }
                let run = &w[a..j];
                each(if run.len() <= 3 {
                    vec![run.iter().collect()]
                } else {
                    (0..run.len() - 2).map(|k| run[k..k + 3].iter().collect()).collect()
                });
            } else {
                j += 1;
            }
        }
        // then the Latin parts, stemmed
        j = 0;
        while j < w.len() {
            if is_latin(w[j]) {
                let a = j;
                while j < w.len() && is_latin(w[j]) {
                    j += 1;
                }
                let part: String = w[a..j].iter().collect();
                each(vec![stem(&part)]);
            } else {
                j += 1;
            }
        }
        // then the word whole, when it is more than one Latin part (orders-api, v1.2)
        let latin: String = w.iter().filter(|c| !is_thai(**c)).collect();
        let latin = latin.trim_matches(|c| c == '.' || c == '-');
        if !latin.is_empty() && !latin.chars().all(is_latin) {
            each(vec![latin.to_string()]);
        }
    }
}

#[allow(dead_code)] // a search reads a question by its units: the next part to port
pub fn units(text: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    each_unit(text, |u| out.push(u));
    out
}

pub fn terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    each_unit(text, |u| out.extend(u));
    out
}

pub fn phrase(text: &str) -> String {
    let t = py::squeeze(&lower(&norm(text)));
    t.trim_matches(|c| " .,;:`*_\"'()".contains(c)).to_string()
}

// --- code fences

static CODE_FENCE: LazyLock<fancy_regex::Regex> = LazyLock::new(|| fancy(r"(?sm)^(`{3,}|~{3,}).*?^\1[ \t]*$"));

/// The text less its fenced code, as `CODE_FENCE.sub("", text)`.
pub fn without_fences(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("```") && !text.contains("~~~") {
        return std::borrow::Cow::Borrowed(text);
    }
    CODE_FENCE.replace_all(text, "")
}

// --- a glossary's lines

static BLOCK_LINE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?m)^[ \t]*(?:[-*+][ \t]+)?([^=!\n]{1,80}?)[ \t]*!=[ \t]*([^=!\n]{1,80}?)[ \t]*$")
});
static GLOSSARY_ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"^[ \t]*(?:[-*+][ \t]+)?(.+?)[ \t]*$"));
static DEFINED_AS: LazyLock<Regex> = LazyLock::new(|| re(r"[ \t]+(?::|—|–)[ \t]+"));

/// (groups, blocks) of a glossary note: `a = b = c` (words that mean the same), ` : what it means` after them or
/// after one word, `a != b` (two words that never do). Groups are (words as written, definition).
pub fn glossary_entries(body: &str) -> (Vec<(Vec<String>, String)>, Vec<(String, String)>) {
    let text = without_fences(body);
    let blocks: Vec<(String, String)> =
        BLOCK_LINE.captures_iter(&text).map(|c| (c[1].to_string(), c[2].to_string())).collect();
    let rest = BLOCK_LINE.replace_all(&text, "");
    let mut groups = Vec::new();
    for line in py::splitlines(&rest) {
        let Some(m) = GLOSSARY_ITEM.captures(line) else { continue };
        let first = py::lstrip(line);
        if first.starts_with('#') || first.starts_with('>') || first.starts_with('|') {
            continue;
        }
        let item = m.get(1).unwrap().as_str();
        let (head, meaning) = match DEFINED_AS.find(item) {
            Some(cut) => (py::strip(&item[..cut.start()]), &item[cut.end()..]),
            None => (py::strip(item), ""),
        };
        let has_meaning = DEFINED_AS.find(item).is_some();
        let words: Vec<String> = if head.contains('=') {
            head.split('=').map(str::to_string).collect()
        } else if has_meaning && !meaning.is_empty() {
            vec![head.to_string()]
        } else {
            Vec::new()
        };
        if words.is_empty()
            || meaning.chars().count() > 500
            || words.iter().any(|w| {
                let s = py::strip(w);
                s.is_empty() || s.chars().count() > 80 || py::split_ws(w).len() > 6
            })
        {
            continue;
        }
        groups.push((words, py::squeeze(meaning)));
    }
    (groups, blocks)
}

// --- words a note itself says mean the same

const STOP: [&str; 23] = ["the", "a", "an", "of", "and", "or", "for", "to", "in", "on", "at", "by", "with", "is", "are",
    "be", "as", "from", "see", "e.g", "i.e", "eg", "ie"];

fn is_stop_word(w: &str) -> bool {
    STOP.contains(&lower(w).as_str())
}

static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| re(r"`[^`\n]*`"));
static DEF_PAREN: LazyLock<Regex> = LazyLock::new(|| re(r"[(（][ \t]*([^()（）\n]{1,60}?)[ \t]*[)）]"));
static DEF_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)[ \t]*(หรือที่เรียกว่า|หรือเรียกว่า|เรียกอีกอย่างว่า|ย่อมาจาก|also known as|a\.k\.a\.|aka|stands for|short for)[ \t]*")
});
static ACRONYM: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z][A-Z0-9&]{1,7}s?$"));
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| re(r".*[.,;:!?)\]][ \t]+"));
static LATIN_TAIL: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [1, 4].map(|most| re(&format!(r"([A-Za-z][{W}'-]*(?:[ \t]+[A-Za-z][{W}'-]*){{0,{}}})[ \t]*$", most - 1)))
});
static LATIN_HEAD: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"^[ \t]*([A-Za-z][{W}'-]*(?:[ \t]+[A-Za-z][{W}'-]*){{0,5}})")));
static TERM_BAD: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(r"https?:|[/\\:@#=<>{{}}\[\]|]|\.[{W}]{{1,4}}$|^[\d\s.,:\-]+$"))
});

fn is_acronym(text: &str) -> bool {
    ACRONYM.is_match(text)
}

fn initials<'a>(words: impl Iterator<Item = &'a str>) -> String {
    lower(&words.filter_map(|w| w.chars().next()).collect::<String>())
}

/// The words' initials spell the acronym, with or without its small words (SLA, MTTR, POS).
pub fn spells(words: &[&str], acronym: &str) -> bool {
    let a = lower(acronym.strip_suffix('s').unwrap_or(acronym));
    !words.is_empty()
        && !is_stop_word(words[0])
        && (a == initials(words.iter().copied().filter(|w| !is_stop_word(w))) || a == initials(words.iter().copied()))
}

fn rstrip_marks(s: &str) -> &str {
    s.trim_end_matches([' ', '\t', ',', ';', ':'])
}

fn lstrip_marks(s: &str) -> &str {
    s.trim_start_matches([' ', '\t', ',', ';', ':'])
}

/// The last English words before a point, within its sentence (at most `most`, no stop word first), or "". An
/// acronym last is taken alone.
fn latin_tail(text: &str, most: usize) -> String {
    let text = SENTENCE.replace_all(rstrip_marks(text), "");
    let found = LATIN_TAIL[if most == 1 { 0 } else { 1 }].captures(&text);
    let mut ws: Vec<&str> = found.as_ref().map(|c| py::split_ws(c.get(1).unwrap().as_str())).unwrap_or_default();
    if let Some(last) = ws.last() {
        if is_acronym(last) && most > 1 && !ws.iter().all(|w| is_acronym(w)) {
            return last.to_string();
        }
    }
    while !ws.is_empty() && is_stop_word(ws[0]) {
        ws.remove(0);
    }
    ws.join(" ")
}

fn latin_head(text: &str) -> String {
    let found = LATIN_HEAD.captures(text);
    let mut ws: Vec<&str> = found.as_ref().map(|c| py::split_ws(c.get(1).unwrap().as_str())).unwrap_or_default();
    while ws.last().is_some_and(|w| is_stop_word(w)) {
        ws.pop();
    }
    ws.join(" ")
}

/// The Thai word at the end (`last`) or start of a text: without a word cutter, a run of ten letters or fewer
/// whole; with one, its last (first) word, joined by the word beside it when it is three letters or fewer and that
/// one is no stop word (ระบบ|จะ|ตัด|รอบ → ตัดรอบ, ใน|คิว → คิว); "" when it cannot tell.
fn thai_end(text: &str, cutter: Option<&crate::thai::ThaiWords>, last: bool) -> String {
    let run: String = if last {
        let t = rstrip_marks(text);
        let n = t.chars().rev().take_while(|c| is_thai(*c)).count();
        t.chars().skip(t.chars().count() - n).collect()
    } else {
        lstrip_marks(text).chars().take_while(|c| is_thai(*c)).collect()
    };
    if run.is_empty() {
        return run;
    }
    let run = norm(&run);
    let Some(cutter) = cutter else {
        return if run.chars().count() <= 10 { run } else { String::new() };
    };
    let mut ws = cutter.cut_run(&run);
    if !last {
        ws.reverse();
    }
    let Some(end) = ws.last() else { return String::new() };
    if cutter.stopwords.contains(end.as_str()) {
        return String::new();
    }
    let mut pick: Vec<&String> = vec![end];
    if end.chars().count() <= 3 && ws.len() > 1 && !cutter.stopwords.contains(ws[ws.len() - 2].as_str()) {
        pick.insert(0, &ws[ws.len() - 2]);
    }
    if !last {
        pick.reverse();
    }
    pick.into_iter().map(String::as_str).collect()
}

/// A dictionary word from mined text, or "" when it is not one: 2–40 letters, at most five words, no path, URL,
/// file name, number or code.
pub fn term_of(text: &str) -> String {
    let t = phrase(text);
    let n = t.chars().count();
    if !(2..=40).contains(&n) || py::split_ws(&t).len() > 5 || TERM_BAD.is_match(&t) {
        return String::new();
    }
    t
}

fn last_char_thai(s: &str) -> bool {
    s.chars().next_back().is_some_and(is_thai)
}

fn has_ascii_letter(s: &str) -> bool {
    s.bytes().any(|b| b.is_ascii_alphabetic())
}

/// Pairs of words a note itself says mean the same, as (a, b, kind): `ตัดรอบ (cutoff)` (paren), `SLA (service level
/// agreement)` (abbr), `X aka Y` (aka), `X stands for Y` (stands). Code is left out.
pub fn mine_pairs(body: &str, cutter: Option<&crate::thai::ThaiWords>) -> Vec<(String, String, &'static str)> {
    if !body.contains(['(', '（']) && !DEF_WORDS.is_match(body) {
        return Vec::new();
    }
    let stripped = without_fences(body);
    let text = INLINE_CODE.replace_all(&stripped, " ");
    let mut out: Vec<(String, String, &'static str)> = Vec::new();
    for line in py::splitlines(&text) {
        for m in DEF_PAREN.captures_iter(line) {
            let (inner, left) = (py::strip(m.get(1).unwrap().as_str()), &line[..m.get(0).unwrap().start()]);
            let mut found = None;
            if is_acronym(inner) {
                let sentence = SENTENCE.replace_all(rstrip_marks(left), "");
                let all = py::split_ws(&sentence);
                let ws = &all[all.len().saturating_sub(8)..];
                found = (0..ws.len()).find(|k| spells(&ws[*k..], inner)).map(|k| (ws[k..].join(" "), inner.to_string(), "abbr"));
            } else {
                let one = latin_tail(left, 1);
                if is_acronym(&one) && spells(&py::split_ws(inner), &one) {
                    found = Some((one, inner.to_string(), "abbr"));
                } else if has_thai(inner) && !has_ascii_letter(inner) && !last_char_thai(left) {
                    found = Some((latin_tail(left, 4), inner.to_string(), "paren"));
                } else if has_ascii_letter(inner) && !has_thai(inner) && last_char_thai(py::rstrip(left)) {
                    found = Some((thai_end(left, cutter, true), inner.to_string(), "paren"));
                }
            }
            out.extend(found);
        }
        for m in DEF_WORDS.captures_iter(line) {
            let whole = m.get(0).unwrap();
            let (left, right, word) = (&line[..whole.start()], &line[whole.end()..], lower(m.get(1).unwrap().as_str()));
            let a = if last_char_thai(py::rstrip(left)) { thai_end(left, cutter, true) } else { latin_tail(left, 4) };
            let b = if py::lstrip(right).chars().next().is_some_and(is_thai) { thai_end(right, cutter, false) } else { latin_head(right) };
            let mut kind = if ["ย่อมาจาก", "stands for", "short for"].contains(&word.as_str()) { "stands" } else { "aka" };
            if (is_acronym(&a) && spells(&py::split_ws(&b), &a)) || (is_acronym(&b) && spells(&py::split_ws(&a), &b)) {
                kind = "abbr";
            }
            out.push((a, b, kind));
        }
    }
    let mut pairs: Vec<(String, String, &'static str)> = Vec::new();
    for (a, b, kind) in out {
        let (a, b) = (term_of(&a), term_of(&b));
        if !a.is_empty() && !b.is_empty() && a != b && !pairs.iter().any(|p| p.0 == a && p.1 == b && p.2 == kind) {
            pairs.push((a, b, kind));
        }
    }
    pairs
}

// --- ticket and merge-request ids

static REF: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy(&format!(
        r"(?<![{W}/])(?:[A-Z][A-Z0-9]{{1,9}}-\d{{1,7}}|[{W}.\-]*![0-9]{{1,7}}|MR-?\d{{1,7}}|PR-?\d{{1,7}})(?![{W}\-])"
    ))
});

/// Ticket and merge-request ids a note mentions (BUG-12, PAY-1043, orders-api!34, MR-7), sorted, each once.
pub fn refs_in(sources: &[String], body: &str) -> Vec<String> {
    let text = format!("{} {}", body, sources.join(" "));
    if !text.contains('-') && !text.contains('!') && !text.contains("MR") && !text.contains("PR") {
        return Vec::new();
    }
    let text = without_fences(&text);
    let mut out: Vec<String> = REF
        .find_iter(&text)
        .flatten()
        .filter(|m| !m.as_str().starts_with('!'))
        .map(|m| m.as_str().to_uppercase().trim_start_matches(['.', '-']).to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

// --- a question's words

/// `WORD.findall(text)`: a letter, digit, `_` or Thai letter, then any of those and `.` `-`.
pub fn find_words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < chars.len() {
        if !is_word_start(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_word_char(chars[i]) {
            i += 1;
        }
        out.push(chars[start..i].iter().collect());
    }
    out
}

/// The lower-case words of a text, each once, sorted.
pub fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = find_words(text).iter().map(|w| lower(w)).collect();
    out.sort();
    out.dedup();
    out
}

pub fn lower_str(text: &str) -> String {
    lower(text)
}

/// `[0-9a-z_]+` in a text, one after another.
pub fn latin_parts(text: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    for c in text.chars() {
        if is_latin(c) {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

// words that say how a question is asked, not what it is about: left out of a search (never out of the index)
const STOP_EN: &str = "a an the of to in on at by for with from as and or but if then than so not no is are was were be been \
being do does did done can could will would shall should may might must have has had i you he she it we they me us \
them my your our their this that these those what which who whom whose when where why how there here about into over \
under again more most some any all each other such only own same too very just also please";
pub const STOP_TH: &str = "ที่ และ ของ ใน การ ความ เป็น มี จะ ให้ ว่า แล้ว ก็ กับ จาก โดย ต้อง ได้ ไหม มั้ย หรือ ทำไม อย่างไร ยังไง \
ทำยังไง ทำอย่างไร อะไร ไร เมื่อไหร่ เมื่อไร ที่ไหน ไหน ใคร บ้าง ครับ ค่ะ คะ นะ หน่อย ช่วย อยาก ขอ เรา ผม ฉัน \
อะ อ่ะ ปะ ป่ะ ป่าว มั่ง ดิ สิ จ้ะ จ้า ฮะ เนอะ ล่ะ หรอ เหรอ คับ เท่าไหร่ เท่าไร ยังไงบ้าง กี่ \
ที่ใด ผู้ใด อันใด สิ่งใด เหตุใด หรือไม่ หรือเปล่า รึเปล่า เช่นไร ประการใด";

static STOP_TERMS: LazyLock<std::collections::HashSet<String>> =
    LazyLock::new(|| STOP_EN.split_whitespace().map(stem).collect());
static STOP_THAI: LazyLock<std::collections::HashSet<&'static str>> = LazyLock::new(|| STOP_TH.split_whitespace().collect());

/// A Thai unit's run: its three-letter pieces put back together.
pub fn run_of(unit: &[String]) -> String {
    let mut run = unit[0].clone();
    for g in &unit[1..] {
        run.extend(g.chars().last());
    }
    run
}

/// A unit of a question that is only how it is asked (of, can, ทำไม, ยังไง).
pub fn is_stop(unit: &[String]) -> bool {
    if has_thai(&unit[0]) {
        return STOP_THAI.contains(run_of(unit).as_str());
    }
    unit.len() == 1 && STOP_TERMS.contains(&unit[0])
}

// words that frame a request or a question at its start or end (อธิบาย…, สรุปเรื่อง…, …คืออะไร, …ที, explain …): how
// it is asked there; in the middle of it they are what it is about (เอกสารขั้นตอนคืนเงิน keeps ขั้นตอน)
const FRAME_TH: &str = "สรุป อธิบาย บอก ขั้นตอน วิธี เรื่อง รายละเอียด คือ หมายถึง รู้ ทราบ ถาม ที ด้วย เลย ฟัง";
const FRAME_EN: &str = "explain summarize summarise describe tell steps step overview details detail";

// the counting words กี่ asks by (กี่โมง asks a time, กี่บาท an amount); a noun after กี่ (มีกี่ warehouse) is a subject
const COUNTS_TH: &str = "โมง ชั่วโมง นาที วินาที วัน เดือน ปี ครั้ง คน ชิ้น อัน บาท เปอร์เซ็นต์ รอบ ข้อ แบบ ประเภท ขั้นตอน";

static COUNTS: LazyLock<std::collections::HashSet<&'static str>> =
    LazyLock::new(|| COUNTS_TH.split_whitespace().collect());

static FRAME: LazyLock<std::collections::HashSet<String>> = LazyLock::new(|| {
    FRAME_TH.split_whitespace().map(str::to_string).chain(FRAME_EN.split_whitespace().map(stem)).collect()
});

// Thai heads a compound is made on (ค่า+ขนส่ง: a shipping fee, not a fee and shipping apart): a question's head and
// the word after it are one subject, which no note may stand in for by the head and a piece of the word
pub const HEADS_TH: [&str; 5] = ["ค่า", "ใบ", "ผู้", "นัก", "ช่าง"];

/// Whether a Thai word is a head a compound is made on.
pub fn compound_head(word: &str) -> bool {
    HEADS_TH.contains(&word)
}

/// Whether a word (a Thai word, or an English one as typed or stemmed) only frames a question at its ends.
fn framing(word: &str) -> bool {
    if has_thai(word) {
        return FRAME.contains(word) || STOP_THAI.contains(word);
    }
    let s = stem(word);
    FRAME.contains(&s) || STOP_TERMS.contains(&s)
}

/// The words of a question less its frame: the framing words at either end, and a counting word after กี่
/// (กี่โมง asks a time, not about โมง); the words whole when nothing else is left.
pub fn topic<T>(words: Vec<T>, key: impl Fn(&T) -> String) -> Vec<T> {
    let keys: Vec<String> = words.iter().map(&key).collect();
    let frame = |i: usize| framing(&keys[i]) || (i > 0 && keys[i - 1] == "กี่" && COUNTS.contains(keys[i].as_str()));
    let (mut a, mut b) = (0, keys.len());
    while a < b && frame(a) {
        a += 1;
    }
    while b > a && frame(b - 1) {
        b -= 1;
    }
    if a == b {
        return words;
    }
    words.into_iter().skip(a).take(b - a).collect()
}
