//! Whether the notes a context shows answer the question: every rule in one place.
//!
//! What is known of each note shown is gathered once and kept apart (`Seen`): how near the meaning search put it,
//! whether it was judged at all, whether it lists the questions it answers, whether the question names it. The
//! words the notes write are counted by `coverage_of`. Then:
//!
//! | # | when | the answer |
//! |---|------|------------|
//! | 1 | several angles were asked and one is sure of the note it put first (`angle_sure`) | stands |
//! | 2 | several angles, none sure, the meaning search on | weak, by the words the notes write |
//! | 3 | every note is only near the question (`Meant::unsure`), none named, and they write under 80% of the question or under four of its words | weak, by the words they write |
//! | 4 | the meaning search judged every note and put each below its floor, and a word is missing or each note lists its questions and is not named | weak |
//! | 5 | the notes hold under half of the question's words, or lack a compound of it (`coverage_of`) | weak |
//! | 6 | otherwise | stands |
//!
//! 1 and 2 are for several angles, 3 to 5 for a question asked one way; 3 and 4 cannot both hold (one needs every
//! note found by meaning, the other none). Of an answer that stands (1 or 6) with the meaning search on, when the
//! notes write half the question or more, the words none of them writes are named (`unsaid`).
//! A weak answer is still shown: the reader is told what the notes lack and searches again.

use crate::context::{coverage_of, question_names, question_words, Coverage, QWord, COVER_WEAK};
use crate::index::Library;
use crate::lexicon::Lexicon;
use crate::note::Note;
use crate::vectors::Meant;
use std::rc::Rc;

/// (the share of the question a note holds, the words of it the note holds), a note shown each.
pub type Each = Vec<(f64, Vec<String>)>;

/// What is known of a note shown, against the question.
struct Seen {
    /// How near the meaning search put it; None below its floor, or when it was not judged.
    meant: Option<Meant>,
    /// Whether the meaning search has vectors of its current text (it was judged).
    embedded: bool,
    /// Whether it lists the questions it answers.
    lists: bool,
    /// Whether the question names it, or an identifier it holds.
    named: bool,
}

/// The coverage of a question by the notes shown, with its verdict (`Coverage::weak`) and its leads (`unsaid`).
/// `meaning`: the meaning search is on for this scope. `angles`: None for a question asked one way; for several
/// angles, whether one of them is sure of a note.
pub fn judge(
    lib: &Library, lexicon: &Lexicon, question: &str, words: &[QWord], notes: &[Rc<Note>], meaning: bool,
    angles: Option<bool>,
) -> (Coverage, Each) {
    // a note the meaning search found answers in its own words: it holds the question (5 is in `coverage_of`)
    let (mut cover, mut each) = coverage_of(lib, lexicon, words, notes, false);
    let written = || coverage_of(lib, lexicon, words, notes, true);
    match angles {
        Some(true) => cover.weak = false, // 1
        Some(false) if meaning => {
            (cover, each) = written(); // 2
            cover.weak = true;
        }
        Some(false) => {}
        None => {
            let seen: Vec<Seen> = notes
                .iter()
                .map(|n| Seen {
                    meant: lib.meant(n.id),
                    embedded: lib.embedded(n.id),
                    lists: lib.has_asked(n.id),
                    named: question_names(question, n),
                })
                .collect();
            // 4: a note with no vectors was not judged and says nothing either way; a name, a code or an
            // identifier the question writes still answers
            let below = seen.iter().all(|s| s.meant.is_none() && s.embedded);
            let unlisted = seen.iter().all(|s| s.lists && !s.named);
            if meaning && below && (cover.share < 1.0 || !cover.missing.is_empty() || unlisted) {
                cover.weak = true;
            }
            // 3: text only as near as text on the subject gets; a full question the notes also write most of is
            // kept rather than discarded for unusual phrasing
            if seen.iter().all(|s| s.meant.as_ref().is_some_and(Meant::unsure) && !s.named) {
                let (by_words, by_words_each) = written();
                if !(by_words.share >= 0.80 && by_words.found.len() >= 4) {
                    (cover, each) = (by_words, by_words_each);
                    cover.weak = true;
                }
            }
        }
    }
    // 6: found by meaning hides a word none of the notes writes (tmux in "a new tmux session"); notes that write
    // little of the question answer in other words or the other language, and their words say nothing
    if !cover.weak && meaning {
        let by_words = written().0;
        if by_words.share >= COVER_WEAK {
            cover.unsaid = by_words.missing.into_iter().filter(|w| !cover.missing.contains(w)).collect();
        }
    }
    (cover, each)
}

/// Whether one angle of a question is sure of the note it put first: the meaning search is, the angle names the
/// note, or (the word search took the note for an answer and it has no vectors, or the meaning search is off) by the
/// words the note writes alone the angle is not weak; an angle that is all frame is sure.
pub fn angle_sure(lib: &Library, lexicon: &Lexicon, angle: &str, top: &Rc<Note>, scope: &str, meaning: bool) -> bool {
    let by_words = || {
        let words = question_words(lib, lexicon, angle, scope);
        words.is_empty() || !coverage_of(lib, lexicon, &words, std::slice::from_ref(top), true).0.weak
    };
    if meaning {
        lib.meant(top.id).is_some_and(|m| !m.unsure()) || question_names(angle, top) || (lib.unjudged(top.id) && by_words())
    } else {
        by_words()
    }
}
