//! Reads from the name of a station where it is.
//!
//! Operators put the place into the names of their routers, mostly as the code of the nearest airport:
//! `r6-ams1-nl.example.net` is in Amsterdam. That is far more reliable than databases, which often only know the head
//! office of the company that owns the address.

use glowping_core::map::{distance, Site};

/// Codes, other spellings, name, country, latitude, longitude.
type Hub = (&'static [&'static str], &'static [&'static str], &'static str, &'static str, f32, f32);

const HUBS: &[Hub] = &[
    (&["fra", "ffm", "fkt", "frnkge"], &["frankfurt", "frankfurt am main"], "Frankfurt", "DE", 50.11, 8.68),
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
    (&["vie", "win", "vienat"], &["wien", "vienna"], "Wien", "AT", 48.21, 16.37),
    (&["szg"], &["salzburg"], "Salzburg", "AT", 47.81, 13.05),
    (&["grz"], &["graz"], "Graz", "AT", 47.07, 15.44),
    (&["lnz"], &["linz"], "Linz", "AT", 48.31, 14.29),
    (&["zrh", "zch"], &["zurich", "zuerich"], "Zürich", "CH", 47.37, 8.54),
    (&["gva"], &["geneva", "geneve", "genf"], "Genève", "CH", 46.20, 6.14),
    (&["bsl"], &["basel"], "Basel", "CH", 47.56, 7.59),
    (&["brn"], &["bern"], "Bern", "CH", 46.95, 7.45),
    (&["ams", "adm", "asd", "amstnl"], &["amsterdam"], "Amsterdam", "NL", 52.37, 4.90),
    (&["rtm"], &["rotterdam"], "Rotterdam", "NL", 51.92, 4.48),
    (&["ein"], &["eindhoven"], "Eindhoven", "NL", 51.44, 5.47),
    (&["bru", "bxl"], &["brussels", "bruxelles", "brussel"], "Brussel", "BE", 50.85, 4.35),
    (&["anr"], &["antwerp", "antwerpen"], "Antwerpen", "BE", 51.22, 4.40),
    (&["lux"], &["luxembourg"], "Luxembourg", "LU", 49.61, 6.13),
    (&["par", "prs", "cdg", "parsfr"], &["paris"], "Paris", "FR", 48.86, 2.35),
    (&["mrs", "mcs"], &["marseille"], "Marseille", "FR", 43.30, 5.37),
    (&["lys", "lyo"], &["lyon"], "Lyon", "FR", 45.76, 4.84),
    (&["sxb", "sbg"], &["strasbourg"], "Strasbourg", "FR", 48.57, 7.75),
    (&["rbx"], &["roubaix"], "Roubaix", "FR", 50.69, 3.17),
    (&["gra"], &["gravelines"], "Gravelines", "FR", 50.99, 2.13),
    (&["lil"], &["lille"], "Lille", "FR", 50.63, 3.06),
    (&["bod"], &["bordeaux"], "Bordeaux", "FR", 44.84, -0.58),
    (&["tls"], &["toulouse"], "Toulouse", "FR", 43.60, 1.44),
    (&["lon", "ldn", "lhr", "thn", "londen"], &["london"], "London", "GB", 51.51, -0.13),
    (&["man"], &["manchester"], "Manchester", "GB", 53.48, -2.24),
    (&["edi"], &["edinburgh"], "Edinburgh", "GB", 55.95, -3.19),
    (&["bhx"], &["birmingham"], "Birmingham", "GB", 52.49, -1.89),
    (&["dub"], &["dublin"], "Dublin", "IE", 53.35, -6.26),
    (&["mad", "mdrdsp"], &["madrid"], "Madrid", "ES", 40.42, -3.70),
    (&["bcn"], &["barcelona"], "Barcelona", "ES", 41.39, 2.17),
    (&["vlc"], &["valencia"], "Valencia", "ES", 39.47, -0.38),
    (&["lis"], &["lisbon", "lisboa"], "Lisboa", "PT", 38.72, -9.14),
    (&["opo"], &["porto"], "Porto", "PT", 41.15, -8.61),
    (&["mil", "mxp", "mlanit"], &["milan", "milano"], "Milano", "IT", 45.46, 9.19),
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
    (&["kbp", "iev", "kie"], &["kyiv", "kiev"], "Kyiv", "UA", 50.45, 30.52),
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
        &["sjc", "sjo", "snjsca", "pao", "plalca", "fmt"],
        &["sanjose", "san jose", "palo alto", "santa clara", "fremont"],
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
    (&["gru", "sao", "saplbr"], &["saopaulo", "sao paulo"], "São Paulo", "BR", -23.55, -46.63),
    (&["gig"], &["rio de janeiro"], "Rio de Janeiro", "BR", -22.91, -43.17),
    (&["eze"], &["buenosaires", "buenos aires"], "Buenos Aires", "AR", -34.60, -58.38),
    (&["scl", "sgo"], &["santiago"], "Santiago", "CL", -33.45, -70.67),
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
    (&["sin", "sgp", "sngpsi"], &["singapore"], "Singapore", "SG", 1.35, 103.82),
    (&["kul", "kslrml"], &["kuala lumpur"], "Kuala Lumpur", "MY", 3.139, 101.687),
    (&["bkk"], &["bangkok"], "Bangkok", "TH", 13.76, 100.50),
    (&["cgk", "jkt"], &["jakarta"], "Jakarta", "ID", -6.21, 106.85),
    (&["mnl"], &["manila"], "Manila", "PH", 14.60, 120.98),
    (&["hkg", "hnk", "newthk", "tkokhk"], &["hongkong", "hong kong"], "Hong Kong", "HK", 22.32, 114.17),
    (&["tpe", "taiptp"], &["taipei"], "Taipei", "TW", 25.03, 121.57),
    (&["pek", "bjs"], &["beijing"], "Beijing", "CN", 39.90, 116.41),
    (&["pvg", "sha"], &["shanghai"], "Shanghai", "CN", 31.23, 121.47),
    (&["icn", "sel", "seolko"], &["seoul"], "Seoul", "KR", 37.57, 126.98),
    (&["tyo", "nrt", "hnd", "tokyjp"], &["tokyo"], "Tokyo", "JP", 35.68, 139.69),
    (&["osa", "kix", "itm", "osakjp"], &["osaka"], "Osaka", "JP", 34.69, 135.50),
    (&["syd", "sydnau"], &["sydney"], "Sydney", "AU", -33.87, 151.21),
    (&["mel"], &["melbourne"], "Melbourne", "AU", -37.81, 144.96),
    (&["bne"], &["brisbane"], "Brisbane", "AU", -27.47, 153.03),
    (&["per"], &["perth"], "Perth", "AU", -31.95, 115.86),
    (&["akl"], &["auckland"], "Auckland", "NZ", -36.85, 174.76),
    (&["hnl"], &["honolulu"], "Honolulu", "US", 21.31, -157.86),
    (&["san"], &["sandiego", "san diego"], "San Diego", "US", 32.72, -117.16),
    (&["sat"], &["sanantonio", "san antonio"], "San Antonio", "US", 29.42, -98.49),
    (&["aus"], &["austin"], "Austin", "US", 30.27, -97.74),
    (&["elp"], &["elpaso", "el paso"], "El Paso", "US", 31.76, -106.49),
    (&["abq"], &["albuquerque"], "Albuquerque", "US", 35.08, -106.65),
    (&["okc"], &["oklahoma city"], "Oklahoma City", "US", 35.47, -97.52),
    (&["oma"], &["omaha"], "Omaha", "US", 41.26, -95.93),
    (&["smf"], &["sacramento"], "Sacramento", "US", 38.58, -121.49),
    (&["bna"], &["nashville"], "Nashville", "US", 36.16, -86.78),
    (&["mem"], &["memphis"], "Memphis", "US", 35.15, -90.05),
    (&["jan"], &[], "Jackson", "US", 32.30, -90.18),
    (&["msy"], &["neworleans", "new orleans"], "New Orleans", "US", 29.95, -90.07),
    (&["jax"], &["jacksonville"], "Jacksonville", "US", 30.33, -81.66),
    (&["rdu"], &["raleigh"], "Raleigh", "US", 35.78, -78.64),
    (&["cvg"], &["cincinnati"], "Cincinnati", "US", 39.10, -84.51),
    (&["cle"], &["cleveland"], "Cleveland", "US", 41.50, -81.69),
    (&["pit"], &["pittsburgh"], "Pittsburgh", "US", 40.44, -80.00),
    (&["ind"], &["indianapolis"], "Indianapolis", "US", 39.77, -86.16),
    (&["yyc"], &["calgary"], "Calgary", "CA", 51.05, -114.07),
    (&["yow"], &["ottawa"], "Ottawa", "CA", 45.42, -75.70),
    (&["ywg"], &["winnipeg"], "Winnipeg", "CA", 49.90, -97.14),
    (&["yhz"], &["halifax"], "Halifax", "CA", 44.65, -63.57),
    (&["gdl"], &["guadalajara"], "Guadalajara", "MX", 20.67, -103.35),
    (&["mty"], &["monterrey"], "Monterrey", "MX", 25.69, -100.32),
    (&["pty"], &["panama city"], "Panamá", "PA", 8.98, -79.52),
    (&["lim"], &["lima"], "Lima", "PE", -12.05, -77.04),
    (&["bsb"], &["brasilia"], "Brasília", "BR", -15.79, -47.88),
    (&["poa"], &["portoalegre", "porto alegre"], "Porto Alegre", "BR", -30.03, -51.23),
    (&["cwb"], &["curitiba"], "Curitiba", "BR", -25.43, -49.27),
    (&[], &["fortaleza"], "Fortaleza", "BR", -3.73, -38.52),
    (&["los"], &["lagos"], "Lagos", "NG", 6.52, 3.38),
    (&["acc"], &["accra"], "Accra", "GH", 5.60, -0.19),
    (&["cmn"], &["casablanca"], "Casablanca", "MA", 33.57, -7.59),
    (&["dur"], &["durban"], "Durban", "ZA", -29.86, 31.02),
    (&["skg", "the"], &["thessaloniki"], "Thessaloníki", "GR", 40.64, 22.94),
    (&["bio", "bil"], &["bilbao"], "Bilbao", "ES", 43.26, -2.93),
    (&["agp"], &["malaga"], "Málaga", "ES", 36.72, -4.42),
    (&["nte"], &["nantes"], "Nantes", "FR", 47.22, -1.55),
    (&["bgo"], &["bergen"], "Bergen", "NO", 60.39, 5.32),
    (&["trd"], &["trondheim"], "Trondheim", "NO", 63.43, 10.40),
    (&["aar"], &["aarhus"], "Aarhus", "DK", 56.16, 10.20),
    (&["tku"], &["turku"], "Turku", "FI", 60.45, 22.27),
    (&[], &["lund"], "Lund", "SE", 55.70, 13.19),
    (&[], &["vaxjo"], "Växjö", "SE", 56.88, 14.81),
    (&[], &["jonkoping"], "Jönköping", "SE", 57.78, 14.16),
    (&[], &["linkoping"], "Linköping", "SE", 58.41, 15.62),
    (&[], &["norrkoping"], "Norrköping", "SE", 58.59, 16.19),
    (&["msq"], &["minsk"], "Minsk", "BY", 53.90, 27.56),
    (&["kiv"], &["chisinau"], "Chișinău", "MD", 47.01, 28.86),
    (&["skp"], &["skopje"], "Skopje", "MK", 42.00, 21.43),
    (&["sjj"], &["sarajevo"], "Sarajevo", "BA", 43.86, 18.41),
    (&["tia"], &["tirana"], "Tirana", "AL", 41.33, 19.82),
    (&["lca"], &["nicosia", "limassol"], "Lefkosía", "CY", 35.19, 33.38),
    (&["tbs"], &["tbilisi"], "Tbilisi", "GE", 41.72, 44.78),
    (&["evn"], &["yerevan"], "Yerevan", "AM", 40.18, 44.51),
    (&["gyd"], &["baku"], "Bakı", "AZ", 40.41, 49.87),
    (&["ala"], &["almaty"], "Almaty", "KZ", 43.24, 76.95),
    (&["tas"], &["tashkent"], "Toshkent", "UZ", 41.30, 69.24),
    (&["svx"], &["yekaterinburg", "ekaterinburg"], "Yekaterinburg", "RU", 56.84, 60.61),
    (&["ovb"], &["novosibirsk"], "Novosibirsk", "RU", 55.01, 82.94),
    (&["amm"], &["amman"], "Amman", "JO", 31.95, 35.93),
    (&["kwi"], &["kuwait city"], "Kuwait City", "KW", 29.38, 47.99),
    (&["doh"], &["doha"], "Doha", "QA", 25.29, 51.53),
    (&["ruh"], &["riyadh"], "Riyadh", "SA", 24.71, 46.68),
    (&["jed"], &["jeddah"], "Jeddah", "SA", 21.49, 39.19),
    (&["khi"], &["karachi"], "Karachi", "PK", 24.86, 67.01),
    (&["lhe"], &["lahore"], "Lahore", "PK", 31.55, 74.34),
    (&["hyd"], &["hyderabad"], "Hyderabad", "IN", 17.39, 78.49),
    (&["ccu"], &["kolkata"], "Kolkata", "IN", 22.57, 88.36),
    (&["dac"], &["dhaka"], "Dhaka", "BD", 23.81, 90.41),
    (&["cmb"], &["colombo"], "Colombo", "LK", 6.93, 79.86),
    (&["sgn"], &["hochiminh", "ho chi minh city"], "Ho Chi Minh City", "VN", 10.82, 106.63),
    (&["han"], &["hanoi"], "Hà Nội", "VN", 21.03, 105.85),
    (&["pnh"], &["phnom penh"], "Phnom Penh", "KH", 11.56, 104.92),
    (&["szx"], &["shenzhen"], "Shenzhen", "CN", 22.54, 114.06),
    (&[], &["guangzhou"], "Guangzhou", "CN", 23.13, 113.26),
    (&["pus"], &["busan"], "Busan", "KR", 35.18, 129.08),
    (&["fuk"], &["fukuoka"], "Fukuoka", "JP", 33.59, 130.40),
    (&["adl"], &["adelaide"], "Adelaide", "AU", -34.93, 138.60),
    (&["cbr"], &["canberra"], "Canberra", "AU", -35.28, 149.13),
    (&["wlg"], &["wellington"], "Wellington", "NZ", -41.29, 174.78),
    (&["chc"], &["christchurch"], "Christchurch", "NZ", -43.53, 172.64),
];

/// These also mean something else in names (a "metropolitan area network", a "storage area network"). They only count
/// with a number attached or together with their country.
const DOUBTFUL: &[&str] = &[
    "acc", "ala", "arn", "ash", "ath", "aus", "bil", "bio", "bre", "bud", "chi", "cle", "dac", "dal", "del", "den", "dur", "ein", "ess", "gig", "got", "gra", "ham", "han", "hel",
    "ind", "jan", "las", "led", "lim", "los", "man", "mel", "mem", "mia", "mil", "mum", "par", "per", "pit", "rom", "san", "sat", "sea", "sel", "sin", "sto", "str", "tas", "the",
    "tia", "win",
];

/// Operators with codes of their own, which would mean something else elsewhere.
const OPERATORS: &[(&str, &[(&str, &str)])] = &[
    (
        ".ip.twelve99.net",
        &[
            ("ash", "iad"),
            ("atl", "atl"),
            ("bpt", "bud"),
            ("chi", "chi"),
            ("ddf", "dus"),
            ("dls", "dfw"),
            ("hls", "hel"),
            ("las", "lax"),
            ("mai", "mia"),
            ("mei", "mil"),
            ("oso", "osl"),
            ("rest", "iad"),
            ("sea", "sea"),
            ("sng", "sin"),
            ("sto", "sto"),
            ("tky", "tyo"),
            ("war", "waw"),
            ("win", "vie"),
        ],
    ),
    (".telstraglobal.net", &[("hkth", "hkg"), ("kssd", "icn"), ("ksyd", "icn"), ("sgpl", "sin"), ("ulhc", "lon")]),
];

/// Endings that belong to a registry, not to a company: in `sydney.edu.au` the company is `sydney`.
const REGISTRIES: &[&str] = &["ac", "co", "com", "edu", "go", "gob", "gov", "ne", "net", "or", "org"];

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
    // The exchange DE-CIX is in many countries.
    let name = name.trim_end_matches('.').to_ascii_lowercase().replace("de-cix", "decix");
    if let Some(rest) = name.strip_suffix(".de.net.dtag.de") {
        let plate = rest.rsplit('.').next()?;
        return PLATES.iter().find(|(known, _)| *known == plate).and_then(|(_, code)| by_code(code)).map(site);
    }
    let labels: Vec<&str> = name.split('.').collect();
    let parts: Vec<&str> = name.split(['.', '-', '_']).collect();
    if let Some((_, table)) = OPERATORS.iter().find(|(domain, _)| name.ends_with(domain)) {
        let plain = |part: &str| part.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
        let found = parts.iter().find_map(|part| table.iter().find(|(code, _)| *code == plain(part)));
        if let Some((_, code)) = found {
            return by_code(code).map(site);
        }
    }
    // The domain itself names the company, not the place.
    let country = labels.last().filter(|last| last.len() == 2);
    let registry = country.is_some() && labels.len() > 2 && REGISTRIES.contains(&labels[labels.len() - 2]);
    let own = labels.len().saturating_sub(if registry { 3 } else { 2 });
    // A code without a number can also be an abbreviation of anything. One with a number is the better clue.
    let mut weak = None;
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
            let own_country = hub.3.to_ascii_lowercase();
            if numbered || parts.contains(&own_country.as_str()) {
                return Some(site(hub));
            }
            // A Polish company with `fra` in a name has a line to Frankfurt, but the router may be at home.
            let abroad = country.is_some_and(|country| *country != own_country);
            if !DOUBTFUL.contains(&letters) && !abroad {
                weak = weak.or(Some(hub));
            }
        }
    }
    weak.map(site)
}

/// The usual spelling of a city from a database with English names.
pub fn known_city(name: &str) -> Option<Site> {
    let name = name.to_lowercase();
    HUBS.iter().find(|hub| hub.1.contains(&name.as_str())).map(site)
}

/// In kilometers. Suburbs say less than the city everybody knows, and the data is not that exact anyway.
const REGION: f32 = 40.0;

/// The large city a place belongs to, otherwise the place itself.
pub fn region_of(place: Site) -> Site {
    let near = HUBS.iter().map(|hub| (distance(&site(hub), &place), hub)).filter(|(far, _)| *far <= REGION);
    near.min_by(|(a, _), (b, _)| a.total_cmp(b)).map_or(place, |(_, hub)| site(hub))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suburbs_belong_to_their_city() {
        let region = |city: &str, latitude, longitude| {
            let place = Site {
                city: city.into(),
                country: String::new(),
                latitude,
                longitude,
            };
            region_of(place).city
        };
        assert_eq!(region("Darmstadt", 49.87, 8.65), "Frankfurt");
        assert_eq!(region("Bonn", 50.73, 7.10), "Köln");
        assert_eq!(region("Groningen", 53.22, 6.57), "Groningen");
    }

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
            ("ae-1.r20.londen12.uk.bb.gin.ntt.net", Some("London")),
            ("ae-9.r23.sngpsi07.sg.bb.gin.ntt.net", Some("Singapore")),
            ("las-b24-link.ip.twelve99.net", Some("Los Angeles")),
            ("mei-b6-link.ip.twelve99.net", Some("Milano")),
            ("i-1005.sgpl-core03.telstraglobal.net", Some("Singapore")),
            ("ae1.r23.ewr01.icn.netarch.akamai.com", Some("New York")),
            ("vie-sb6-i.VIE.AT.NET.DTAG.DE", Some("Wien")),
            ("ae1.rt1.the.gr.example.net", Some("Thessaloníki")),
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
            ("www.sydney.edu.au", None),
            ("www.u-tokyo.ac.jp", None),
            ("de-cix.as24748.fra.example.pl", None),
            ("stl.campus.example.or.ke", None),
            ("ae1.the.example.net", None),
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
        assert!(PLATES.iter().chain(OPERATORS.iter().flat_map(|(_, table)| *table)).all(|(_, code)| by_code(code).is_some()));
        assert_eq!(known_city("Cologne").unwrap().city, "Köln");
    }
}
