//! What the history consists of.

use serde::Serialize;

/// One measurement in the list. All times are milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub id: i64,
    pub host: String,
    pub ip: String,
    /// How the first step was made; the program knows the meaning.
    pub link: u8,
    pub began: i64,
    pub ended: i64,
    pub sent: u32,
    /// In percent.
    pub loss: f32,
    pub average: Option<f32>,
    /// Minutes in which something was wrong.
    pub trouble: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Minute {
    pub at: i64,
    pub sent: u32,
    pub lost: u32,
    pub average: Option<f32>,
    pub worst: Option<f32>,
    pub state: String,
}
