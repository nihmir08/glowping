//! Takes the place of the history in programs that do not keep one, and spares them the database.

use crate::{Entry, Minute};

/// There is none, and the compiler knows it.
pub enum History {}

type Result<T> = std::io::Result<T>;

impl History {
    pub fn save(&self, _: &Entry, _: &str, _: Option<&Minute>) -> Result<i64> {
        match *self {}
    }

    pub fn get(&self, _: i64) -> Result<Option<(Entry, String, Vec<Minute>)>> {
        match *self {}
    }

    pub fn clear(&self, _: i64) -> Result<()> {
        match *self {}
    }
}
