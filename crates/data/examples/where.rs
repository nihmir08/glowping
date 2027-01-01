//! Prints the place of every address on the input: `echo 1.1.1.1 | cargo run -q --example where -- <file>`

fn main() {
    let places = glowping_data::Places::open(std::env::args().nth(1).expect("path to the database").as_ref()).expect("readable database");
    println!("created {}", places.created());
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let found = line.trim().parse().ok().and_then(|ip| places.find(ip));
        println!(
            "{}\t{}",
            line.trim(),
            found.map_or("-".into(), |site| format!("{}, {} ({:.2}, {:.2})", site.city, site.country, site.latitude, site.longitude))
        );
    }
}
