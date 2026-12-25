//! Identischer Test in beiden Quellständen. Ohne Transport und Treiber.
use super::*;
use std::time::Instant;

#[test]
#[ignore = "Langzeitmessung mit lokalem Journal"]
fn dauerbetrieb() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("betrieb-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let guard = ledger::acquire(&dir, 1)?;
    let mut b = ledger::Ledger::open(&dir)?;
    let mut cards = [
        Card {
            bus: 1,
            free: 7000,
            total: 8192,
            uuid: 1,
            ..Default::default()
        },
        Card {
            bus: 2,
            free: 24000,
            total: 24576,
            uuid: 2,
            ..Default::default()
        },
    ];
    let mut paare = Vec::with_capacity(40000);
    let mut warm = Vec::with_capacity(40000);
    for i in 1..=40000 {
        let t = Instant::now();
        assert_eq!(
            b.handle(1, [2, 1, 1000, 1 + i % 8, 2000, 1, 0, 0], &cards, i * 10)?[0],
            0
        );
        assert_eq!(
            b.handle(1, [5, 0, 0, 0, 0, 0, 0, 0], &cards, i * 10 + 1)?[0],
            0
        );
        paare.push(t.elapsed().as_nanos());
    }
    assert_eq!(
        b.handle(1, [2, 1, 1000, 42, 2000, 100, 0, 0], &cards, 500000)?[0],
        0
    );
    cards[0].free -= 1000;
    assert_eq!(b.handle(1, [3, 0, 0, 0, 0, 0, 0, 0], &cards, 500001)?[0], 0);
    assert_eq!(b.handle(1, [4, 0, 0, 0, 0, 0, 0, 0], &cards, 500002)?[0], 0);
    for i in 1..=40000 {
        let start = 500000 + i * 11;
        let t = Instant::now();
        assert_eq!(b.handle(1, [7, 0, 0, 0, 0, 10, 0, 0], &cards, start)?[0], 0);
        assert_eq!(
            b.handle(1, [4, 0, 0, 0, 0, 0, 0, 0], &cards, start + 2)?[0],
            0
        );
        warm.push(t.elapsed().as_nanos());
    }
    assert_eq!(b.handle(1, [5, 0, 0, 0, 0, 0, 0, 0], &cards, 940003)?[0], 0);
    drop(b);
    drop(guard);
    let t = Instant::now();
    let b = ledger::Ledger::open(&dir)?;
    let start = t.elapsed().as_micros();
    assert_eq!(b.pending(1), 0);
    drop(b);
    for (name, mut v) in [("Paar", paare), ("Warmzyklus", warm)] {
        v.sort_unstable();
        println!("{name} ns {} {}", v[19999], v[39599]);
    }
    println!("Neustart us {start}");
    fs::remove_dir_all(dir)
}
