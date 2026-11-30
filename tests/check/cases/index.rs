//! jotjam index (the tables it writes are checked by tests/check_index.rs; here, what it says).

use super::{Case, Module};
use crate::argv;
use crate::sample::Sample;

fn cases(_sample: &Sample) -> Vec<Case> {
    vec![Case::new(argv!["index", "--quick"]), Case::new(argv!["index", "--bogus"]), Case::new(argv!["index", "--quick", "x"])]
}

pub fn module() -> Module {
    Module { mask: Some(r"\d+\.\ds"), ..Module::new(cases) } // how long it took
}
