//! jotjam on throwaway shelves, as a program seen from outside: `cargo test --release --test program`.
//!
//! Every test runs the jotjam binary ($JOTJAM_BIN, else the one cargo built) and reads what it prints, how it exits,
//! and what it leaves on the shelves and in the index. Nothing here links the program in.

mod fixture;

mod agent;
mod dictionary;
mod finding;
mod graph;
mod lint;
mod mcp;
mod reading;
mod recall;
mod routes;
mod scale;
mod vectors;
mod vocabularies;
mod writing;
