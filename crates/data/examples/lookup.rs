//! Prints the network of every address on the input, one per line: `echo 1.1.1.1 | cargo run -q --example lookup`

fn main() {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let found = line.trim().parse().ok().and_then(glowping_data::network_of);
        println!("{}\t{}", line.trim(), found.map_or("0\t\t".into(), |n| format!("{}\t{}\t{}", n.asn, n.country, n.name)));
    }
}
