//! Finds out where the stations of a route are.
//!
//! There are good clues (the name of a router mentions its place, exchanges are where they are) and bad ones (databases
//! often only know the head office of the company). Time helps to tell them apart: an answer cannot travel faster than
//! light in glass, and a detour takes longer.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub city: String,
    /// Two letters.
    pub country: String,
    pub latitude: f32,
    pub longitude: f32,
}

/// What is known about a station.
#[derive(Clone, Debug, Default)]
pub struct Clue {
    /// Shortest response time in milliseconds.
    pub best: Option<f32>,
    /// From its name, or because it belongs to an exchange.
    pub sure: Option<Site>,
    /// From a database.
    pub vague: Option<Site>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Name,
    /// It answers as quickly as a station whose place is known, lies between two of them, or the database agrees.
    Neighbor,
    /// Only a database says so, but the times fit.
    Database,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    #[serde(flatten)]
    pub site: Site,
    pub source: Source,
}

/// Kilometers per millisecond, in glass.
const LIGHT: f32 = 200.0;
/// Cities are large and their position in the data is a rough middle.
const TOLERANCE: f32 = 150.0;
/// Places this close together are one: suburbs, airports, data centers outside the city.
const NEAR: f32 = 70.0;
/// Routers answer more or less quickly. So many milliseconds may be missing for a distance.
const SLACK: f32 = 1.5;
/// Two stations that differ less than this are in the same region: there and back, light gets 100 kilometers far.
const TOGETHER: f32 = 1.0;
/// A station that takes so much longer than the one before is not in the same city, whatever its name says.
const ELSEWHERE: f32 = 8.0;

/// In kilometers, on the surface of the earth.
pub fn distance(a: &Site, b: &Site) -> f32 {
    let (lat1, lat2) = (a.latitude.to_radians(), b.latitude.to_radians());
    let (half_lat, half_lon) = ((lat2 - lat1) / 2.0, (b.longitude - a.longitude).to_radians() / 2.0);
    let h = half_lat.sin().powi(2) + lat1.cos() * lat2.cos() * half_lon.sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

/// Two stations that answer within `a` and `b` milliseconds cannot be further apart than the way from one to the other
/// past this computer.
fn possible(between: f32, a: f32, b: f32) -> bool {
    between <= (a + b) / 2.0 * LIGHT + TOLERANCE
}

/// Takes away places until the remaining ones do not contradict each other.
fn sort_out(places: &mut [Option<Site>], best: &[Option<f32>]) {
    loop {
        let contradictions = |i: usize| {
            let (Some(place), Some(time)) = (&places[i], best[i]) else { return 0 };
            let others = (0..places.len()).filter(|&j| j != i);
            others
                .filter(|&j| matches!((&places[j], best[j]), (Some(other), Some(its)) if !possible(distance(place, other), time, its)))
                .count()
        };
        // The one that contradicts most others goes first. Between two, the later one is more likely wrong.
        let worst = (0..places.len()).map(|i| (contradictions(i), i)).filter(|(count, _)| *count > 0).max();
        let Some((_, worst)) = worst else { return };
        places[worst] = None;
    }
}

/// The place of every station, as far as it can be believed.
pub fn trace(clues: &[Clue]) -> Vec<Option<Found>> {
    let best: Vec<Option<f32>> = clues.iter().map(|clue| clue.best).collect();
    let mut sure: Vec<Option<Site>> = clues.iter().map(|clue| clue.sure.clone()).collect();
    sort_out(&mut sure, &best);

    // Whatever reaches a later station has passed this one, so it cannot really be slower. Routers that answer late
    // look further away than they are.
    let mut times = best.clone();
    for i in (0..times.len().saturating_sub(1)).rev() {
        times[i] = match (times[i], times[i + 1]) {
            (Some(own), Some(later)) => Some(own.min(later)),
            (own, later) => own.or(later),
        };
    }
    // The end of a line to another city often bears the name of the city where the line begins.
    let named: Vec<usize> = (0..sure.len()).filter(|&i| sure[i].is_some()).collect();
    if let [.., before, last] = named[..] {
        let same = matches!((&sure[before], &sure[last]), (Some(a), Some(b)) if distance(a, b) <= NEAR);
        if same && matches!((times[before], times[last]), (Some(a), Some(b)) if b - a > ELSEWHERE) {
            sure[last] = None;
        }
    }
    let within = |a: usize, b: usize, most: f32| matches!((times[a], times[b]), (Some(a), Some(b)) if (a - b).abs() <= most);
    // On long ways times differ more, without meaning anything.
    let roughly = |a: usize, b: usize, most: f32, share: f32| within(a, b, most.max(times[a].unwrap_or(0.0) * share));
    // There and back along the line takes at least this long.
    let fits = |from: (&Site, usize), to: (&Site, usize)| match (times[from.1], times[to.1]) {
        (Some(before), Some(after)) => distance(from.0, to.0) * 2.0 / LIGHT <= after - before + SLACK,
        _ => true,
    };

    let neighbor = |site: &Site| Found {
        site: site.clone(),
        source: Source::Neighbor,
    };
    let certain = |i: usize| -> Option<Found> {
        if let Some(site) = &sure[i] {
            return Some(Found {
                site: site.clone(),
                source: Source::Name,
            });
        }
        // Silent stations are not worth a place of their own.
        clues[i].best?;
        let before = sure[..i].iter().rposition(Option::is_some).and_then(|n| Some((sure[n].as_ref()?, n)));
        let after = sure[i + 1..].iter().position(Option::is_some).map(|n| n + i + 1).and_then(|n| Some((sure[n].as_ref()?, n)));
        let close = clues[i].vague.as_ref().and_then(|vague| {
            let near = [before, after]
                .into_iter()
                .flatten()
                .filter(|(site, n)| distance(site, vague) <= NEAR && roughly(*n, i, 3.0 * TOGETHER, 0.05));
            near.map(|(site, _)| site).min_by(|a, b| distance(a, vague).total_cmp(&distance(b, vague)))
        });
        let between = before.zip(after).filter(|((a, _), (b, _))| distance(a, b) <= NEAR).map(|((a, _), _)| a);
        // What comes after a known station is reached through it. Before it, less is certain.
        let behind = before.filter(|(_, n)| within(*n, i, TOGETHER));
        let quick = behind.or(after.filter(|(_, n)| within(*n, i, TOGETHER / 2.0))).map(|(site, _)| site);
        close.or(between).or(quick).map(neighbor)
    };
    let mut found: Vec<Option<Found>> = (0..clues.len()).map(certain).collect();

    // For the rest there is only the database. Stations in a row that answer equally quickly are in one place, so they
    // vote: the entries for single routers are often wrong.
    let mut i = 0;
    while i < found.len() {
        if found[i].is_some() || best[i].is_none() {
            i += 1;
            continue;
        }
        let end = (i..found.len())
            .find(|&n| found[n].is_some() || (best[n].is_some() && !roughly(i, n, TOGETHER, 0.02)))
            .unwrap_or(found.len());
        let last = (0..i).rev().find_map(|n| found[n].clone().map(|found| (found, n)));
        let next = (end..found.len()).find_map(|n| found[n].clone().map(|found| (found, n)));
        let suitable = |n: usize| {
            clues[n].best.and(clues[n].vague.as_ref()).filter(|vague| {
                let left = last.as_ref().is_none_or(|(last, before)| {
                    let back = last.source != Source::Database && distance(&last.site, vague) <= NEAR && !roughly(*before, n, ELSEWHERE, 0.15);
                    !back && fits((&last.site, *before), (vague, n))
                });
                left && next.as_ref().is_none_or(|(next, after)| fits((vague, n), (&next.site, *after)))
            })
        };
        let candidates: Vec<&Site> = (i..end).filter_map(suitable).collect();
        let votes = |site: &Site| candidates.iter().filter(|other| distance(other, site) <= NEAR).count();
        // Among equals the one closest to the target: the addresses of servers are known better than those of routers. At
        // the very beginning it is the first one, which is next door.
        let chosen = candidates
            .iter()
            .enumerate()
            .max_by_key(|(n, site)| (votes(site), if last.is_none() { candidates.len() - n } else { *n }))
            .map(|(_, site)| Found {
                site: (*site).clone(),
                source: Source::Database,
            });
        let place = chosen.or_else(|| last.filter(|(_, before)| within(*before, i, TOGETHER)).map(|(last, _)| last));
        for n in (i..end).filter(|&n| best[n].is_some()) {
            found[n] = place.clone();
        }
        i = end;
    }

    let mut all: Vec<Option<Site>> = found.iter().map(|found| found.as_ref().map(|found| found.site.clone())).collect();
    sort_out(&mut all, &best);
    found.into_iter().zip(all).map(|(found, kept)| found.filter(|_| kept.is_some())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(city: &str) -> Site {
        let (latitude, longitude) = match city {
            "Frankfurt" => (50.11, 8.68),
            "Offenbach" => (50.10, 8.78),
            "Amsterdam" => (52.37, 4.90),
            "Groningen" => (53.22, 6.57),
            "Berlin" => (52.52, 13.40),
            "Würzburg" => (49.79, 9.95),
            "Unterföhring" => (48.19, 11.66),
            "New York" => (40.71, -74.01),
            "Sydney" => (-33.87, 151.21),
            _ => panic!("{city}"),
        };
        Site {
            city: city.into(),
            country: "XX".into(),
            latitude,
            longitude,
        }
    }

    /// Time, place from the name, place from the database; empty for none.
    fn route(stations: &[(f32, &str, &str)]) -> Vec<String> {
        let some = |city: &str| (!city.is_empty()).then(|| site(city));
        let clues: Vec<Clue> = stations
            .iter()
            .map(|(best, sure, vague)| Clue {
                best: (*best > 0.0).then_some(*best),
                sure: some(sure),
                vague: some(vague),
            })
            .collect();
        trace(&clues)
            .into_iter()
            .map(|found| {
                found.map_or("-".into(), |found| {
                    format!("{}{}", found.site.city, if found.source == Source::Database { "?" } else { "" })
                })
            })
            .collect()
    }

    #[test]
    fn measures_the_earth() {
        assert!((distance(&site("Frankfurt"), &site("Berlin")) - 424.0).abs() < 10.0);
        assert!((distance(&site("Frankfurt"), &site("New York")) - 6200.0).abs() < 60.0);
        assert_eq!(distance(&site("Sydney"), &site("Sydney")), 0.0);
    }

    #[test]
    fn names_win_over_head_offices() {
        // There and back between two cities. The database only knows where the companies have their offices.
        let found = route(&[
            (20.0, "", ""),
            (24.0, "", "Frankfurt"),
            (19.0, "Frankfurt", "Offenbach"),
            (29.0, "Amsterdam", "Offenbach"),
            (27.5, "", "Groningen"),
            (28.0, "Amsterdam", "Berlin"),
            (25.5, "Frankfurt", "Berlin"),
            (27.0, "Frankfurt", "Würzburg"),
            (28.0, "", "Würzburg"),
            (25.5, "Frankfurt", "Frankfurt"),
        ]);
        assert_eq!(
            found,
            [
                "Frankfurt",
                "Frankfurt",
                "Frankfurt",
                "Amsterdam",
                "Amsterdam",
                "Amsterdam",
                "Frankfurt",
                "Frankfurt",
                "Frankfurt",
                "Frankfurt"
            ]
        );
    }

    #[test]
    fn a_database_is_believed_only_if_the_times_fit() {
        // Berlin is possible, a detour past Munich within one millisecond is not.
        assert_eq!(
            route(&[(5.5, "", "Berlin"), (7.1, "", "Unterföhring"), (8.6, "", "Unterföhring"), (8.8, "Frankfurt", "")]),
            ["Berlin?", "-", "Frankfurt", "Frankfurt"]
        );
        // An address of a company from Sydney that answers within 14 milliseconds.
        assert_eq!(route(&[(9.0, "Frankfurt", ""), (14.0, "", "Sydney")]), ["Frankfurt", "-"]);
        assert_eq!(route(&[(9.0, "Frankfurt", ""), (88.0, "", "New York")]), ["Frankfurt", "New York?"]);
    }

    #[test]
    fn even_names_can_be_wrong() {
        assert_eq!(
            route(&[(8.0, "Frankfurt", ""), (11.0, "New York", ""), (12.0, "Frankfurt", "")]),
            ["Frankfurt", "Frankfurt", "Frankfurt"]
        );
    }

    #[test]
    fn slow_routers_do_not_hide_the_way() {
        // The second one answers late. What counts is that the third is reached quickly.
        assert_eq!(route(&[(8.0, "Frankfurt", ""), (60.0, "", "New York"), (11.0, "", "New York")]), ["Frankfurt", "-", "-"]);
    }

    #[test]
    fn what_answers_as_quickly_is_in_the_same_region() {
        // A large website with a server next door. The database knows its head office.
        assert_eq!(
            route(&[(0.5, "Frankfurt", ""), (0.6, "Frankfurt", ""), (1.3, "", ""), (1.3, "", "New York")]),
            ["Frankfurt", "Frankfurt", "Frankfurt", "Frankfurt"]
        );
        // The same, but nothing except the database knows the first place either.
        assert_eq!(route(&[(0.5, "", "Frankfurt"), (1.3, "", "New York")]), ["Frankfurt?", "Frankfurt?"]);
        assert_eq!(route(&[(0.5, "Frankfurt", ""), (4.0, "", "")]), ["Frankfurt", "-"], "too far to tell");
    }

    #[test]
    fn entries_of_the_database_vote() {
        assert_eq!(
            route(&[(0.5, "Frankfurt", ""), (30.1, "", "Groningen"), (30.4, "", "Berlin"), (30.2, "", "Berlin")]),
            ["Frankfurt", "Berlin?", "Berlin?", "Berlin?"]
        );
        // Ten milliseconds after Frankfurt nothing is in Frankfurt any more.
        assert_eq!(
            route(&[(0.5, "Frankfurt", ""), (11.0, "", "Offenbach"), (11.2, "", "Berlin")]),
            ["Frankfurt", "Berlin?", "Berlin?"]
        );
    }

    #[test]
    fn the_end_of_a_long_line_is_not_where_it_begins() {
        assert_eq!(
            route(&[(0.4, "Frankfurt", ""), (16.8, "Frankfurt", ""), (17.4, "", "Berlin")]),
            ["Frankfurt", "Berlin?", "Berlin?"]
        );
        // There and back is something else.
        assert_eq!(
            route(&[(8.0, "Frankfurt", ""), (15.0, "Amsterdam", ""), (19.0, "Frankfurt", "")]),
            ["Frankfurt", "Amsterdam", "Frankfurt"]
        );
    }

    #[test]
    fn silent_stations_have_no_place() {
        assert_eq!(
            route(&[(8.0, "Frankfurt", ""), (0.0, "", "Berlin"), (9.0, "Frankfurt", "")]),
            ["Frankfurt", "-", "Frankfurt"]
        );
        assert!(trace(&[]).is_empty());
    }
}
