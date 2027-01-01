//! Reads from the name of a station where it is.
//!
//! Operators put the place into the names of their routers, mostly as the code of the nearest airport:
//! `r6-ams1-nl.example.net` is in Amsterdam. That is far more reliable than databases, which often only know the head
//! office of the company that owns the address.

use glowping_core::map::Site;

/// Codes, other spellings, name, country, latitude, longitude.
type Hub = (&'static [&'static str], &'static [&'static str], &'static str, &'static str, f32, f32);

const HUBS: &[Hub] = &[
    (&["fra", "ffm", "fkt"], &["frankfurt", "frankfurt am main"], "Frankfurt", "DE", 50.11, 8.68),
    (&["ber", "bln", "txl", "sxf"], &["berlin"], "Berlin", "DE", 52.52, 13.40),
    (&["muc", "mue"], &["muenchen", "munchen", "munich"], "München", "DE", 48.14, 11.58),
    (&["ham", "hbg"], &["hamburg"], "Hamburg", "DE", 53.55, 9.99),
    (&["dus"], &["duesseldorf", "dusseldorf"], "Düsseldorf", "DE", 51.23, 6.78),
    (&["cgn", "kln"], &["koeln", "koln", "cologne"], "Köln", "DE", 50.94, 6.96),
    (&["str", "stg"], &["stuttgart"], "Stuttgart", "DE", 48.78, 9.18),
    (&["nue", "nbg"], &["nuernberg", "nurnberg", "nuremberg"], "Nürnberg", "DE", 49.45, 11.08),
    (&["haj"], &["hannover", "hanover"], "Hannover", "DE", 52.37, 9.73),
    (&["lej"], &["leipzig"], "Leipzig", "DE", 51.34, 12.37),
    (&["drs"], &["dresden"], "Dresden", "DE", 51.05, 13.74),
    (&["bre"], &["bremen"], "Bremen", "DE", 53.08, 8.80),
    (&["dtm"], &["dortmund"], "Dortmund", "DE", 51.51, 7.47),
    (&["ess"], &["essen"], "Essen", "DE", 51.46, 7.01),
    (&["fsn"], &["falkenstein"], "Falkenstein", "DE", 50.48, 12.37),
    (&["erf"], &["erfurt"], "Erfurt", "DE", 50.98, 11.03),
    (&["fkb"], &["karlsruhe"], "Karlsruhe", "DE", 49.01, 8.40),
    (&["scn"], &["saarbruecken"], "Saarbrücken", "DE", 49.24, 7.00),
    (&[], &["mannheim"], "Mannheim", "DE", 49.49, 8.47),
    (&["vie", "win"], &["wien", "vienna"], "Wien", "AT", 48.21, 16.37),
    (&["szg"], &["salzburg"], "Salzburg", "AT", 47.81, 13.05),
    (&["grz"], &["graz"], "Graz", "AT", 47.07, 15.44),
    (&["lnz"], &["linz"], "Linz", "AT", 48.31, 14.29),
    (&["zrh", "zch"], &["zurich", "zuerich"], "Zürich", "CH", 47.37, 8.54),
    (&["gva"], &["geneva", "geneve", "genf"], "Genève", "CH", 46.20, 6.14),
    (&["bsl"], &["basel"], "Basel", "CH", 47.56, 7.59),
    (&["brn"], &["bern"], "Bern", "CH", 46.95, 7.45),
    (&["ams", "adm", "asd"], &["amsterdam"], "Amsterdam", "NL", 52.37, 4.90),
    (&["rtm"], &["rotterdam"], "Rotterdam", "NL", 51.92, 4.48),
    (&["ein"], &["eindhoven"], "Eindhoven", "NL", 51.44, 5.47),
    (&["bru", "bxl"], &["brussels", "bruxelles", "brussel"], "Brussel", "BE", 50.85, 4.35),
    (&["anr"], &["antwerp", "antwerpen"], "Antwerpen", "BE", 51.22, 4.40),
    (&["lux"], &["luxembourg"], "Luxembourg", "LU", 49.61, 6.13),
    (&["par", "prs", "cdg"], &["paris"], "Paris", "FR", 48.86, 2.35),
    (&["mrs", "mcs"], &["marseille"], "Marseille", "FR", 43.30, 5.37),
    (&["lys", "lyo"], &["lyon"], "Lyon", "FR", 45.76, 4.84),
    (&["sxb", "sbg"], &["strasbourg"], "Strasbourg", "FR", 48.57, 7.75),
    (&["rbx"], &["roubaix"], "Roubaix", "FR", 50.69, 3.17),
    (&["gra"], &["gravelines"], "Gravelines", "FR", 50.99, 2.13),
    (&["lil"], &["lille"], "Lille", "FR", 50.63, 3.06),
    (&["bod"], &["bordeaux"], "Bordeaux", "FR", 44.84, -0.58),
    (&["tls"], &["toulouse"], "Toulouse", "FR", 43.60, 1.44),
    (&["lon", "ldn", "lhr", "thn"], &["london"], "London", "GB", 51.51, -0.13),
    (&["man"], &["manchester"], "Manchester", "GB", 53.48, -2.24),
    (&["edi"], &["edinburgh"], "Edinburgh", "GB", 55.95, -3.19),
    (&["bhx"], &["birmingham"], "Birmingham", "GB", 52.49, -1.89),
    (&["dub"], &["dublin"], "Dublin", "IE", 53.35, -6.26),
    (&["mad"], &["madrid"], "Madrid", "ES", 40.42, -3.70),
    (&["bcn"], &["barcelona"], "Barcelona", "ES", 41.39, 2.17),
    (&["vlc"], &["valencia"], "Valencia", "ES", 39.47, -0.38),
    (&["lis"], &["lisbon", "lisboa"], "Lisboa", "PT", 38.72, -9.14),
    (&["opo"], &["porto"], "Porto", "PT", 41.15, -8.61),
    (&["mil", "mxp"], &["milan", "milano"], "Milano", "IT", 45.46, 9.19),
    (&["rom", "fco"], &["rome", "roma"], "Roma", "IT", 41.90, 12.50),
    (&["trn"], &["torino", "turin"], "Torino", "IT", 45.07, 7.69),
    (&["blq"], &["bologna"], "Bologna", "IT", 44.49, 11.34),
    (&["pmo"], &["palermo"], "Palermo", "IT", 38.12, 13.36),
    (&["cph", "kbn"], &["copenhagen", "kobenhavn"], "København", "DK", 55.68, 12.57),
    (&["sto", "arn"], &["stockholm"], "Stockholm", "SE", 59.33, 18.07),
    (&["got"], &["gothenburg", "goteborg"], "Göteborg", "SE", 57.71, 11.97),
    (&["mma", "mmx"], &["malmo", "malmoe"], "Malmö", "SE", 55.60, 13.00),
    (&["osl"], &["oslo"], "Oslo", "NO", 59.91, 10.75),
    (&["hel"], &["helsinki"], "Helsinki", "FI", 60.17, 24.94),
    (&["waw"], &["warsaw", "warszawa"], "Warszawa", "PL", 52.23, 21.01),
    (&["poz"], &["poznan"], "Poznań", "PL", 52.41, 16.93),
    (&["krk"], &["krakow", "cracow"], "Kraków", "PL", 50.06, 19.94),
    (&["ktw"], &["katowice"], "Katowice", "PL", 50.26, 19.02),
    (&["gdn"], &["gdansk"], "Gdańsk", "PL", 54.35, 18.65),
    (&["wro"], &["wroclaw"], "Wrocław", "PL", 51.11, 17.04),
    (&["prg"], &["prague", "praha"], "Praha", "CZ", 50.08, 14.44),
    (&["brq"], &["brno"], "Brno", "CZ", 49.20, 16.61),
    (&["bts"], &["bratislava"], "Bratislava", "SK", 48.15, 17.11),
    (&["bud"], &["budapest"], "Budapest", "HU", 47.50, 19.04),
    (&["lju"], &["ljubljana"], "Ljubljana", "SI", 46.06, 14.51),
    (&["zag"], &["zagreb"], "Zagreb", "HR", 45.81, 15.98),
    (&["beg"], &["belgrade", "beograd"], "Beograd", "RS", 44.79, 20.45),
    (&["buh", "otp", "buc"], &["bucharest", "bucuresti"], "București", "RO", 44.43, 26.10),
    (&["sof"], &["sofia"], "Sofia", "BG", 42.70, 23.32),
    (&["ath"], &["athens"], "Athína", "GR", 37.98, 23.73),
    (&["ist"], &["istanbul"], "İstanbul", "TR", 41.01, 28.98),
    (&["esb"], &["ankara"], "Ankara", "TR", 39.93, 32.86),
    (&["kbp", "iev"], &["kyiv", "kiev"], "Kyiv", "UA", 50.45, 30.52),
    (&["mow", "svo", "dme", "msk"], &["moscow", "moskva"], "Moskva", "RU", 55.76, 37.62),
    (&["led", "spb"], &["saint petersburg"], "Sankt-Peterburg", "RU", 59.93, 30.34),
    (&["tll"], &["tallinn"], "Tallinn", "EE", 59.44, 24.75),
    (&["rix"], &["riga"], "Rīga", "LV", 56.95, 24.11),
    (&["vno"], &["vilnius"], "Vilnius", "LT", 54.69, 25.28),
    (&["kef"], &["reykjavik"], "Reykjavík", "IS", 64.15, -21.94),
    (
        &["nyc", "nyk", "jfk", "ewr", "lga", "nycmny", "nwrknj"],
        &["newyork", "new york", "newark"],
        "New York",
        "US",
        40.71,
        -74.01,
    ),
    (&["iad", "ash", "dca", "asbnva", "washdc"], &["ashburn", "washington"], "Ashburn", "US", 39.04, -77.49),
    (&["bos", "bstnma"], &["boston"], "Boston", "US", 42.36, -71.06),
    (&["phl", "phlapa"], &["philadelphia"], "Philadelphia", "US", 39.95, -75.17),
    (&["buf"], &["buffalo"], "Buffalo", "US", 42.89, -78.88),
    (&["atl", "atlnga"], &["atlanta"], "Atlanta", "US", 33.75, -84.39),
    (&["clt"], &["charlotte"], "Charlotte", "US", 35.23, -80.84),
    (&["mia", "miamfl"], &["miami"], "Miami", "US", 25.76, -80.19),
    (&["tpa"], &["tampa"], "Tampa", "US", 27.95, -82.46),
    (&["chi", "ord", "chcgil"], &["chicago"], "Chicago", "US", 41.88, -87.63),
    (&["cmh"], &["columbus"], "Columbus", "US", 39.96, -83.00),
    (&["dtw"], &["detroit"], "Detroit", "US", 42.33, -83.05),
    (&["msp"], &["minneapolis"], "Minneapolis", "US", 44.98, -93.27),
    (&["mci"], &["kansascity", "kansas city"], "Kansas City", "US", 39.10, -94.58),
    (&["stl"], &["saint louis"], "St. Louis", "US", 38.63, -90.20),
    (&["dfw", "dal", "dls", "dllstx"], &["dallas"], "Dallas", "US", 32.78, -96.80),
    (&["iah", "hou", "hstntx"], &["houston"], "Houston", "US", 29.76, -95.37),
    (&["den", "dnvrco"], &["denver"], "Denver", "US", 39.74, -104.99),
    (&["phx"], &["phoenix"], "Phoenix", "US", 33.45, -112.07),
    (&["las"], &["lasvegas", "las vegas"], "Las Vegas", "US", 36.17, -115.14),
    (&["slc"], &["saltlakecity", "salt lake city"], "Salt Lake City", "US", 40.76, -111.89),
    (&["lax", "lsanca"], &["losangeles", "los angeles"], "Los Angeles", "US", 34.05, -118.24),
    (
        &["sjc", "sjo", "snjsca", "pao"],
        &["sanjose", "san jose", "palo alto", "santa clara"],
        "San Jose",
        "US",
        37.34,
        -121.89,
    ),
    (&["sfo", "snfcca"], &["sanfrancisco", "san francisco"], "San Francisco", "US", 37.77, -122.42),
    (&["sea", "sttlwa"], &["seattle"], "Seattle", "US", 47.61, -122.33),
    (&["pdx", "hio"], &["portland", "hillsboro"], "Portland", "US", 45.52, -122.68),
    (&["yyz", "yto"], &["toronto"], "Toronto", "CA", 43.65, -79.38),
    (&["yul", "ymq", "bhs"], &["montreal", "beauharnois"], "Montréal", "CA", 45.50, -73.57),
    (&["yvr"], &["vancouver"], "Vancouver", "CA", 49.28, -123.12),
    (&["mex", "qro"], &["mexico city", "queretaro"], "Ciudad de México", "MX", 19.43, -99.13),
    (&["gru", "sao"], &["saopaulo", "sao paulo"], "São Paulo", "BR", -23.55, -46.63),
    (&["gig"], &["rio de janeiro"], "Rio de Janeiro", "BR", -22.91, -43.17),
    (&["eze"], &["buenosaires", "buenos aires"], "Buenos Aires", "AR", -34.60, -58.38),
    (&["scl"], &["santiago"], "Santiago", "CL", -33.45, -70.67),
    (&["bog"], &["bogota"], "Bogotá", "CO", 4.71, -74.07),
    (&["jnb"], &["johannesburg"], "Johannesburg", "ZA", -26.20, 28.05),
    (&["cpt"], &["cape town", "capetown"], "Cape Town", "ZA", -33.92, 18.42),
    (&["cai"], &["cairo"], "Cairo", "EG", 30.04, 31.24),
    (&["nbo"], &["nairobi"], "Nairobi", "KE", -1.29, 36.82),
    (&["tlv"], &["telaviv", "tel aviv"], "Tel Aviv", "IL", 32.09, 34.78),
    (&["dxb"], &["dubai"], "Dubai", "AE", 25.20, 55.27),
    (&["bom", "mum"], &["mumbai"], "Mumbai", "IN", 19.08, 72.88),
    (&["del"], &["delhi", "new delhi"], "Delhi", "IN", 28.61, 77.21),
    (&["maa"], &["chennai"], "Chennai", "IN", 13.08, 80.27),
    (&["blr"], &["bangalore", "bengaluru"], "Bengaluru", "IN", 12.97, 77.59),
    (&["sin", "sgp"], &["singapore"], "Singapore", "SG", 1.35, 103.82),
    (&["kul"], &["kuala lumpur"], "Kuala Lumpur", "MY", 3.139, 101.687),
    (&["bkk"], &["bangkok"], "Bangkok", "TH", 13.76, 100.50),
    (&["cgk", "jkt"], &["jakarta"], "Jakarta", "ID", -6.21, 106.85),
    (&["mnl"], &["manila"], "Manila", "PH", 14.60, 120.98),
    (&["hkg"], &["hongkong", "hong kong"], "Hong Kong", "HK", 22.32, 114.17),
    (&["tpe"], &["taipei"], "Taipei", "TW", 25.03, 121.57),
    (&["pek", "bjs"], &["beijing"], "Beijing", "CN", 39.90, 116.41),
    (&["pvg", "sha"], &["shanghai"], "Shanghai", "CN", 31.23, 121.47),
    (&["icn", "sel"], &["seoul"], "Seoul", "KR", 37.57, 126.98),
    (&["tyo", "nrt", "hnd"], &["tokyo"], "Tokyo", "JP", 35.68, 139.69),
    (&["osa", "kix", "itm"], &["osaka"], "Osaka", "JP", 34.69, 135.50),
    (&["syd"], &["sydney"], "Sydney", "AU", -33.87, 151.21),
    (&["mel"], &["melbourne"], "Melbourne", "AU", -37.81, 144.96),
    (&["bne"], &["brisbane"], "Brisbane", "AU", -27.47, 153.03),
    (&["per"], &["perth"], "Perth", "AU", -31.95, 115.86),
    (&["akl"], &["auckland"], "Auckland", "NZ", -36.85, 174.76),
];

/// These also mean something else in names (a "metropolitan area network", a "storage area network"). They only count
/// with a number attached or together with their country.
const DOUBTFUL: &[&str] = &[
    "arn", "ash", "ath", "bre", "bud", "chi", "dal", "del", "den", "ein", "ess", "gig", "got", "gra", "ham", "hel", "las", "led", "man", "mel", "mia", "mil", "mum", "par", "per",
    "rom", "sea", "sel", "sin", "sto", "str", "win",
];

/// Deutsche Telekom names its routers after the number plates of cars: `f-ed11-i.F.DE.NET.DTAG.DE`.
const PLATES: &[(&str, &str)] = &[
    ("b", "ber"),
    ("d", "dus"),
    ("dd", "drs"),
    ("do", "dtm"),
    ("e", "ess"),
    ("f", "fra"),
    ("h", "haj"),
    ("hb", "bre"),
    ("hh", "ham"),
    ("k", "cgn"),
    ("l", "lej"),
    ("m", "muc"),
    ("n", "nue"),
    ("s", "str"),
];

fn site(hub: &Hub) -> Site {
    Site {
        city: hub.2.into(),
        country: hub.3.into(),
        latitude: hub.4,
        longitude: hub.5,
    }
}

fn by_code(code: &str) -> Option<&'static Hub> {
    HUBS.iter().find(|hub| hub.0.contains(&code))
}

/// The place in the name of a station, if there is one.
pub fn place_in(name: &str) -> Option<Site> {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    if let Some(rest) = name.strip_suffix(".de.net.dtag.de") {
        let plate = rest.rsplit('.').next()?;
        return PLATES.iter().find(|(known, _)| *known == plate).and_then(|(_, code)| by_code(code)).map(site);
    }
    let labels: Vec<&str> = name.split('.').collect();
    let parts: Vec<&str> = name.split(['.', '-', '_']).collect();
    // The domain itself names the company, not the place.
    let own = labels.len().saturating_sub(2);
    // The closer to the domain, the more general: `cust.fra.example.net` before the name of a single machine.
    for part in labels[..own].iter().rev().flat_map(|label| label.split(['-', '_']).rev()) {
        let letters = part.trim_end_matches(|c: char| c.is_ascii_digit());
        let numbered = letters.len() < part.len();
        if !letters.chars().all(|c| c.is_ascii_lowercase()) {
            continue;
        }
        if letters.len() >= 4 {
            if let Some(hub) = HUBS.iter().find(|hub| hub.1.contains(&letters) || hub.0.contains(&letters)) {
                return Some(site(hub));
            }
        } else if let Some(hub) = by_code(letters) {
            let country = hub.3.to_ascii_lowercase();
            if numbered || !DOUBTFUL.contains(&letters) || parts.contains(&country.as_str()) {
                return Some(site(hub));
            }
        }
    }
    None
}

/// The usual spelling of a city from a database with English names.
pub fn known_city(name: &str) -> Option<Site> {
    let name = name.to_lowercase();
    HUBS.iter().find(|hub| hub.1.contains(&name.as_str())).map(site)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_places_from_real_names() {
        for (name, city) in [
            ("a1-2.cr01.fra01.xtom.de", Some("Frankfurt")),
            ("a2.waves.cr01.ams01.xtom.nl", Some("Amsterdam")),
            ("r7-ams1-nl.as5405.net", Some("Amsterdam")),
            ("fra4.bh.as48314.net", Some("Frankfurt")),
            ("lb-140-82-121-3-fra.github.com", Some("Frankfurt")),
            ("ffm-bb1-link.ip.twelve99.net", Some("Frankfurt")),
            ("nyk-bb2-link.ip.twelve99.net", Some("New York")),
            ("ae-1.r20.londen12.uk.bb.gin.ntt.net", None),
            ("be3743.ccr41.iad02.atlas.cogentco.com", Some("Ashburn")),
            ("core1.man2.uk.example.net", Some("Manchester")),
            ("f-ed11-i.F.DE.NET.DTAG.DE", Some("Frankfurt")),
            ("static.88-198-1-1.clients.nuremberg.example.com", Some("Nürnberg")),
            // Nothing in there.
            ("ip-031-019-228-253.vkd63.pools.vodafone-ip.de", None),
            ("one.one.one.one", None),
            ("as5405.frys-ix.net", None),
            ("gw.man.example.net", None),
            ("san.storage.example.com", None),
            ("www.amsterdam.nl", None),
            ("fritz.box", None),
            ("", None),
        ] {
            assert_eq!(place_in(name).map(|site| site.city).as_deref(), city, "{name}");
        }
    }

    #[test]
    fn the_table_is_sound() {
        let mut seen = std::collections::HashSet::new();
        for (codes, names, city, country, latitude, longitude) in HUBS {
            assert!(country.len() == 2 && latitude.abs() < 70.0 && longitude.abs() < 180.0, "{city}");
            for word in codes.iter().chain(*names) {
                assert!(seen.insert(word), "{word} twice");
                assert!(word.chars().all(|c| c.is_ascii_lowercase() || c == ' '), "{word}");
            }
        }
        assert!(DOUBTFUL.iter().all(|code| by_code(code).is_some()));
        assert!(PLATES.iter().all(|(_, code)| by_code(code).is_some()));
        assert_eq!(known_city("Cologne").unwrap().city, "Köln");
    }
}
