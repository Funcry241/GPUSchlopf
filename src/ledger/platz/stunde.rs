// Gleicher Versuch für r13 und r14. Die Modellprozesse sind echt, die Uhr,
// die 20 s Ladezeit und die GPU-Arbeit werden in Sekunden simuliert.
use super::*;

fn stunde(takt: u64) -> ([u64; 2], u64) {
    let d = dir(&format!("stunde-{takt}"));
    let mut b = Ledger::open(&d).unwrap();
    let mut cards = karten();
    cards[1].temp = Some(60);
    let mut rechenzeit = [0; 2];
    let mut laden = 0;
    let mut fertig = [0; 2];
    let mut erstes = None;
    let mut besitz: Option<(u64, Child, u64, bool)> = None;
    let mut naechste = [0, 300];
    for s in 0..3600 {
        let t = s * 1000;
        if let Some((id, k, bis, lief)) = besitz.take() {
            if bis == s {
                if lief {
                    fertig[(id - 1) as usize] += 1;
                    if id == 2 {
                        erstes.get_or_insert(s);
                    }
                    assert_eq!(ruf(&mut b, id, t, &[13])[1], 20_000);
                }
                let r = b
                    .handle(id, [12, id, 20_000, 20_000, 0, 0, 0, 0], &cards, t)
                    .unwrap();
                if r[0] == 0 {
                    assert_eq!(r[1], 20_000);
                    besitz = Some((id, k, s + 20, true));
                } else {
                    assert!(matches!(r[0], 3 | 4));
                    ruf(&mut b, id, t, &[0]);
                    ende(k);
                    // Auch r13 muss auf den tatsächlichen Leerbeleg warten.
                    let start = std::time::Instant::now();
                    while b.pending(1) != 0 {
                        ruf(&mut b, id, t, &[14]);
                        if b.pending(1) != 0 {
                            assert!(
                                start.elapsed() < std::time::Duration::from_secs(5),
                                "Gruppe noch belegt"
                            );
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                    }
                    naechste[(id - 1) as usize] =
                        s + if r[0] == 3 { r[1].div_ceil(1000) } else { 0 };
                }
            } else {
                besitz = Some((id, k, bis, lief));
            }
        }
        // A fragt auch unmittelbar nach der Verdrängung zuerst.
        for (i, versuch) in naechste.iter_mut().enumerate() {
            let id = i as u64 + 1;
            if *versuch > s || besitz.as_ref().is_some_and(|p| p.0 == id) {
                continue;
            }
            let r = b
                .handle(
                    id,
                    [
                        10,
                        1,
                        20480,
                        0,
                        0,
                        id,
                        id,
                        if id == 2 && takt >= 60 {
                            takt * 1000
                        } else {
                            0
                        },
                    ],
                    &cards,
                    t,
                )
                .unwrap();
            if r[0] == 0 {
                assert!(besitz.is_none());
                let k = modellprozess();
                assert_eq!(ruf(&mut b, id, t, &[11, k.id().into()])[0], 0);
                besitz = Some((id, k, s + 20, false));
            } else {
                assert_eq!(r[0], 2);
                ruf(&mut b, id, t, &[0]);
                *versuch = s + if i == 0 { 1 } else { takt };
            }
        }
        if let Some((id, _, _, aktiv)) = &besitz {
            if *aktiv {
                rechenzeit[(*id - 1) as usize] += 1;
            } else {
                laden += 1;
            }
        }
    }
    if let Some((_, k, _, _)) = besitz {
        ende(k);
    }
    drop(b);
    fs::remove_dir_all(d).unwrap();
    println!(
        "Takt {takt} s, A {} s, B {} s, Laden {laden} s, Leerlauf {} s",
        rechenzeit[0],
        rechenzeit[1],
        3600 - rechenzeit.iter().sum::<u64>() - laden
    );
    println!("Takt {takt} s, abgeschlossene Pakete {fertig:?}, erstes B {erstes:?}");
    if env!("CARGO_PKG_VERSION_MINOR") != "13" {
        assert!(erstes.is_some_and(|s| s <= 650));
    }
    (rechenzeit, laden)
}

#[test]
fn stundenvergleich() {
    for takt in [1, 25, 60, 300] {
        let (zeit, laden) = stunde(takt);
        assert!(zeit[0] + zeit[1] + laden <= 3600);
        if env!("CARGO_PKG_VERSION_MINOR") == "13" {
            assert_eq!(zeit[1], 0);
        } else {
            assert!(zeit[0] >= 600 && zeit[1] >= 600);
            assert!(laden < 2000);
        }
    }
}
