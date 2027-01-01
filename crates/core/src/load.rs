//! How much the response time suffers while the line is busy.

use serde::Serialize;

use crate::{
    texts::Texts,
    wording::{Level, Statement},
};

/// One part of the test: nothing going on, downloading, or uploading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Phase {
    /// Milliseconds in the middle.
    pub ping: Option<f32>,
    /// In percent.
    pub loss: f32,
    /// Megabits per second; `None` if nothing is transferred.
    pub speed: Option<f32>,
}

impl Phase {
    /// `samples`: milliseconds, or `None` for a lost packet.
    pub fn of(samples: &[Option<f32>], speed: Option<f32>) -> Self {
        let mut times: Vec<f32> = samples.iter().flatten().copied().collect();
        times.sort_unstable_by(f32::total_cmp);
        let lost = samples.len() - times.len();
        Self {
            ping: times.get(times.len() / 2).copied(),
            loss: if samples.is_empty() { 0.0 } else { lost as f32 * 100.0 / samples.len() as f32 },
            speed,
        }
    }
}

/// Up to this many additional milliseconds nobody notices anything.
const CALM: f32 = 30.0;
/// From here on calls and games stutter.
const MUCH: f32 = 100.0;
const LOSS: f32 = 3.0;

pub fn judge_load(idle: &Phase, down: &Phase, up: &Phase, texts: &Texts) -> Statement {
    let plain = |key: &str| texts.plain(&format!("core.load.{key}"));
    let say = |level, title: &str, text: &[String]| Statement {
        level,
        title: plain(title),
        text: text.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" "),
    };
    let (Some(rest), Some(worst)) = (idle.ping, down.ping.into_iter().chain(up.ping).reduce(f32::max)) else {
        return say(Level::Note, "noneTitle", &[plain("none")]);
    };
    let more = (worst - rest).max(0.0);
    let amount = if more < 10.0 { texts.decimal(more) } else { format!("{more:.0}") };
    let loss = down.loss.max(up.loss);
    if more < CALM && loss < LOSS {
        return say(Level::Good, "goodTitle", &[texts.say("core.load.good", &[("amount", &amount)])]);
    }
    let when = if up.ping == Some(worst) { "core.load.up" } else { "core.load.down" };
    let rises = texts.say(when, &[("amount", &amount)]);
    let lost = if loss < LOSS {
        String::new()
    } else {
        texts.say("core.load.lost", &[("loss", &texts.percent(loss))])
    };
    if more < MUCH {
        say(Level::Warn, "warnTitle", &[rises, lost, plain("warn")])
    } else {
        say(Level::Bad, "badTitle", &[rises, lost, plain("bad")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::tests::{english, german};

    fn phase(ping: f32, loss: f32) -> Phase {
        Phase {
            ping: Some(ping),
            loss,
            speed: Some(100.0),
        }
    }

    #[test]
    fn sums_up_a_phase() {
        let found = Phase::of(&[Some(10.0), None, Some(30.0), Some(12.0)], Some(5.0));
        assert_eq!((found.ping, found.loss), (Some(12.0), 25.0));
        assert_eq!(Phase::of(&[], None), Phase::default());
    }

    #[test]
    fn judges_what_people_notice() {
        let idle = phase(14.0, 0.0);
        for (down, up, level, text) in [
            (phase(18.0, 0.0), phase(21.5, 0.0), Level::Good, "höchstens um 7,5 ms"),
            (phase(60.0, 0.0), phase(30.0, 0.0), Level::Warn, "Beim Herunterladen steigt er um 46 ms. In schnellen"),
            (phase(20.0, 0.0), phase(20.0, 8.0), Level::Warn, "Dabei gehen 8,0 % der Pakete verloren."),
            (phase(60.0, 0.0), phase(314.0, 0.0), Level::Bad, "Beim Hochladen steigt er um 300 ms. Anrufe"),
            // Faster under load than before: measuring noise.
            (phase(12.0, 0.0), phase(13.0, 0.0), Level::Good, "höchstens um 0,0 ms"),
        ] {
            let said = judge_load(&idle, &down, &up, &german());
            assert_eq!(said.level, level, "{}", said.text);
            assert!(said.text.contains(text), "{}", said.text);
            assert_ne!(judge_load(&idle, &down, &up, &english()).text, said.text);
        }
        assert_eq!(judge_load(&Phase::default(), &idle, &idle, &german()).title, "Kein Ergebnis");
    }
}
