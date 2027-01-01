//! What Glowping knows about a route, computed from single answers. No system calls in here, so every rule
//! can be tested with a scripted series of answers.

pub mod input;
pub mod load;
pub mod map;
pub mod outside;
pub mod report;
pub mod route;
pub mod stats;
pub mod texts;
pub mod verdict;
pub mod watch;
pub mod wording;

pub use input::clean_target;
pub use load::{judge_load, Phase};
pub use outside::{judge_outside, next_step, Look, Next};
pub use report::{Format, Report, Station};
pub use route::{Answer, Outcome, Probe, Route, RouteView, Row, Trouble, HISTORY, MAX_TTL};
pub use stats::Stats;
pub use texts::Texts;
pub use verdict::{judge, places, Findings, Mark, Part, Recent, Spot, Verdict};
pub use watch::{News, Seen, Watch};
pub use wording::{Level, Link, State, Statement, Subject};
