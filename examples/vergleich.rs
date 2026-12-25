#![forbid(unsafe_code)]
use std::{hint::black_box, time::Instant};
#[path = "../src/messung.rs"]
mod aktuell;
mod r1 {
    include!("r1.inc");
}
const DATA: [&str; 3] = [
    "NVIDIA GPU A, 00000000:01:00.0, 555.10, 8192, 500, 7600, 12, 46, 37.25",
    "NVIDIA GPU B, 00000000:02:00.0, 555.10, 24000, 0, N/A, 0, [Not Supported], [N/A]",
    "GPU C, 03:00.0, 500, 4096, 2900, 1196, 100, 67, 102.00",
];
fn measure(parse: fn(&str) -> Result<String, String>) -> u128 {
    let start = Instant::now();
    for _ in 0..10000 {
        for s in DATA {
            black_box(parse(black_box(s)).unwrap());
        }
    }
    start.elapsed().as_nanos() / 30000
}
fn main() {
    for s in DATA {
        assert_eq!(r1::parse(s), aktuell::parse(s));
    }
    let mut old = [0; 15];
    let mut new = [0; 15];
    measure(aktuell::parse);
    measure(r1::parse);
    for i in 0..15 {
        if i % 2 == 0 {
            old[i] = measure(r1::parse);
            new[i] = measure(aktuell::parse);
        } else {
            new[i] = measure(aktuell::parse);
            old[i] = measure(r1::parse);
        }
    }
    old.sort_unstable();
    new.sort_unstable();
    println!(
        "ns/Zeile Median: r1={} aktuell={} | p90: r1={} aktuell={}",
        old[7], new[7], old[13], new[13]
    );
    assert!(
        new[7] * 100 <= old[7] * 110,
        "Mehr als 10 % langsamer als r1"
    );
}
