//! Protokoll 4 am Buch des Blood-Dienstes, mit echten Modellprozessen und vorgegebener Uhr.
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::{Card, Frame};
use std::{fs, io::Write, process::Child};

const GROSS: u64 = 1;
/// P40 ohne Bildschirm und eine kleine Karte mit Bildschirm.
fn karten() -> [Card; 2] {
    let c = Card {
        bus: 1,
        free: 24000,
        total: 24576,
        uuid: 7,
        ..Default::default()
    };
    [
        Card {
            bus: 2,
            free: 7500,
            total: 8192,
            display: true,
            uuid: 9,
            ..c
        },
        c,
    ]
}
fn ruf(b: &mut Buch, id: u64, t: u64, r: &[u64]) -> Frame {
    let mut f = [0; 8];
    f[..r.len()].copy_from_slice(r);
    b.handle(id, f, &karten(), t).unwrap()
}
/// Platz samt laufendem Modellprozess.
fn bereit(b: &mut Buch, id: u64) -> Child {
    let k = modellprozess();
    assert_eq!(ruf(b, id, 0, &[10, 0, 20480, 7168])[0], 0);
    assert_eq!(ruf(b, id, 0, &[11, k.id() as u64])[0], 0);
    k
}

#[test]
fn groesse_und_karte() {
    let d = ordner("wahl");
    let mut b = Buch::open(&d).unwrap();
    let r = ruf(&mut b, 1, 0, &[10, 0, 20480, 7168]);
    assert_eq!(r[..6], [0, 1, 20480, 0, 0, 7]);
    // Neben 20480 MiB passt kein zweites Modell. Die Anzeigekarte behält ihre Reserve.
    assert_eq!(ruf(&mut b, 2, 0, &[10, 0, 20480, 7168])[0], 2);
    let r = ruf(&mut b, 2, 0, &[10, 0, 20480, 6000]);
    assert_eq!(r[..4], [0, 2, 6000, 1]);
    // Ein Client ohne Modellprozess hinterlässt nach seinem Ende nichts.
    ruf(&mut b, 1, 0, &[0]);
    assert_eq!(b.pending(1), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn nur_tatsaechliche_zeit_zaehlt() {
    let d = ordner("zeit");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    // Sechs Pakete zu 20 s mit je 92 s Zeitgrenze passen in 180 s.
    for n in 0..6 {
        let t = 1000 + n * 21_000;
        assert_eq!(
            ruf(&mut b, 1, t, &[12, GROSS, 92_000, 10_000])[..2],
            [0, if n < 5 { 92_000 } else { 80_000 }]
        );
        assert_eq!(ruf(&mut b, 1, t + 20_000, &[13])[..2], [0, 20_000]);
    }
    // Der Rest wird gekürzt, darunter folgt eine genaue Wartezeit.
    let t = 130_000;
    assert_eq!(ruf(&mut b, 1, t, &[12, GROSS, 92_000, 10_000])[1], 60_000);
    assert_eq!(ruf(&mut b, 1, t + 60_000, &[13])[1], 60_000);
    let r = ruf(&mut b, 1, t + 60_000, &[12, GROSS, 92_000, 10_000]);
    assert_eq!(r[0], 3);
    let frei = t + 60_000 + r[1];
    // Dieselbe Rechnung nach einem Neustart aus dem Zeitbuch.
    drop(b);
    let mut b = Buch::open(&d).unwrap();
    assert!(!b.fits(GROSS, frei - 1, 10_000));
    assert!(b.fits(GROSS, frei, 10_000));
    ende(k);
    b.platz_abgleichen(frei).unwrap();
    assert_eq!(b.pending(1), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn absturz_haelt_speicher_und_zeit_bis_zum_prozessende() {
    let d = ordner("absturz");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 60_000, 1])[0], 0);
    ruf(&mut b, 1, 2000, &[0]);
    // Der Treiber meldet weiter alles frei, weil das Modell erst noch lädt.
    for neustart in [false, true] {
        if neustart {
            drop(b);
            b = Buch::open(&d).unwrap();
        }
        b.reap().unwrap();
        assert_eq!(b.pending(1), 20480);
        assert_eq!(ruf(&mut b, 2, 3000, &[10, 1, 20480])[0], 2);
    }
    // Auch lange nach Ablauf des Fensters rechnet niemand sonst mit diesem Modell.
    let g = acquire(&d, 3).unwrap();
    let alt = [2, 2, 100, GROSS, 100, 1000];
    assert_eq!(ruf(&mut b, 3, 900_000, &alt)[0], 3);
    ende(k);
    ruf(&mut b, 1, 900_000, &[14]);
    assert_eq!(b.pending(1), 0);
    // Die überzogene Zeit ist berechnet, erst nach der Ruhezeit geht es weiter.
    assert_eq!(ruf(&mut b, 3, 900_001, &alt)[0], 3);
    assert_eq!(ruf(&mut b, 3, 1_321_000, &alt)[0], 0);
    drop(g);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn reihenfolge_und_rueckgabe() {
    let d = ordner("folge");
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(ruf(&mut b, 1, 0, &[10, 0, 7168])[0], 0);
    assert_eq!(ruf(&mut b, 1, 0, &[12, GROSS, 1000, 1])[0], 1);
    let k = modellprozess();
    assert_eq!(ruf(&mut b, 1, 0, &[11, k.id() as u64])[0], 0);
    assert_eq!(ruf(&mut b, 1, 0, &[12, GROSS, 1000, 1])[0], 0);
    // Eine Endmeldung bei laufendem Prozess gilt nicht, auch wenn der Client sie schickt.
    ruf(&mut b, 1, 10, &[14]);
    assert_eq!((b.pending(1), b.rechnet(GROSS)), (7168, true));
    ende(k);
    ruf(&mut b, 1, 20, &[14]);
    // Zweiter Versuch mit der vorigen Laufzeit auf demselben Platz.
    let k = modellprozess();
    assert_eq!(ruf(&mut b, 1, 30, &[11, k.id() as u64])[0], 0);
    // Rückgabe durch Trennen. Die Reihenfolge von Trennen und Prozessende ist gleich.
    ruf(&mut b, 1, 40, &[0]);
    assert_eq!(b.pending(1), 7168);
    ende(k);
    ruf(&mut b, 1, 41, &[14]);
    assert_eq!(b.pending(1), 0);
    drop(b);
    drop(Buch::open(&d).unwrap());
    assert_eq!(fs::metadata(d.join("platzbuch")).unwrap().len(), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn eiliger_auftrag_geht_vor() {
    let d = ordner("eilig");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    let _eilig = acquire(&d, 5).unwrap();
    assert_eq!(
        ruf(&mut b, 5, 1000, &[2, 1, 9000, 42, 9000, 10, 1, 0])[0],
        2
    );
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 1000, 1])[0], 4);
    assert_eq!(ruf(&mut b, 2, 1000, &[10, 1, 1000])[0], 4);
    assert_eq!(ruf(&mut b, 1, 32_000, &[12, GROSS, 1000, 1])[0], 0);
    ende(k);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn dienstausfall_schenkt_keine_zeit() {
    let d = ordner("ausfall");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 60_000, 1])[0], 0);
    // Seit 170 s rechnet das Modell, der Dienst war zwischendurch weg.
    drop(b);
    let pfad = d.join("platzbuch");
    let mut buch = fs::read(&pfad).unwrap();
    let uhr = buch.as_chunks_mut::<8>().0.last_mut().unwrap();
    *uhr = (u64::from_le_bytes(*uhr) - 170_000).to_le_bytes();
    fs::write(&pfad, buch).unwrap();
    let mut b = Buch::open(&d).unwrap();
    assert!(b.tick() >= 171_000);
    ende(k);
    let t = b.tick() + 5000;
    b.platz_abgleichen(t).unwrap();
    assert!((1..=5000).contains(&b.rest(GROSS, t, 92_000)));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn unvollstaendige_letzte_buchung_und_kompaktierung() {
    let d = ordner("journal");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1, &[12, GROSS, 92000, 1])[0], 0);
    drop(b);
    let laenge = || fs::metadata(d.join("platzbuch")).unwrap().len();
    let mut datei = fs::File::options()
        .append(true)
        .open(d.join("platzbuch"))
        .unwrap();
    datei.write_all(&[0; 31]).unwrap();
    drop(datei);
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(laenge(), 64);
    assert!(b.rechnet(GROSS));
    assert_eq!(b.pending(1), 20480);
    ende(k);
    b.reap().unwrap();
    drop(b);
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(b.pending(1), 0);
    assert_eq!(laenge(), 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn zwei_projekte_teilen_modellzeit_ueber_karten() {
    let d = ordner("wechsel");
    let mut b = Buch::open(&d).unwrap();
    let a = bereit(&mut b, 1);
    let z = modellprozess();
    assert_eq!(ruf(&mut b, 2, 0, &[10, 2, 6000])[0], 0);
    assert_eq!(ruf(&mut b, 2, 0, &[11, z.id() as u64])[0], 0);
    assert_eq!(ruf(&mut b, 1, 1, &[12, GROSS, 92000, 1])[1], 92000);
    // Ein überzogenes Fenster sperrt auch die zweite Karte bis zum Ende.
    assert_eq!(ruf(&mut b, 2, 100001, &[12, GROSS, 92000, 1])[0], 2);
    assert_eq!(ruf(&mut b, 1, 100001, &[13])[1], 100000);
    assert_eq!(
        ruf(&mut b, 2, 100002, &[12, GROSS, 92000, 1])[..2],
        [0, 80000]
    );
    assert_eq!(ruf(&mut b, 2, 120002, &[13])[1], 20000);
    assert_eq!(
        ruf(&mut b, 1, 120003, &[12, GROSS, 92000, 1])[..2],
        [0, 60000]
    );
    ende(a);
    ende(z);
    b.platz_abgleichen(120004).unwrap();
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn dauerlast_und_wechsel_nach_300_s() {
    let d = ordner("wechsel300");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    let mut cards = karten();
    cards[1].temp = Some(60);
    let schritt = [12, GROSS, 92_000, 10_000, 0, 0, 0, 0];
    for t in (0..300_000).step_by(20_000) {
        let r = b.handle(1, schritt, &cards, t).unwrap();
        assert_eq!(r[0], 0);
        if t >= 180_000 {
            assert_eq!(r[1], 20_000);
        }
        assert_eq!(ruf(&mut b, 1, t + 20_000, &[13])[1], 20_000);
    }
    assert_eq!(ruf(&mut b, 1, 300_000, &schritt)[0], 3);
    cards[1].temp = Some(70);
    assert_eq!(b.handle(1, schritt, &cards, 300_000).unwrap()[0], 4);
    cards[1].temp = Some(61);
    assert_eq!(b.handle(1, schritt, &cards, 300_000).unwrap()[0], 3);
    cards[1].temp = Some(60);
    assert_eq!(
        b.handle(1, schritt, &cards, 300_000).unwrap()[..2],
        [0, 20_000]
    );
    assert_eq!(ruf(&mut b, 2, 300_001, &[10, 1, 20480])[0], 2);
    ruf(&mut b, 2, 300_002, &[0]);
    ruf(&mut b, 1, 320_000, &[13]);
    assert_eq!(b.handle(1, schritt, &cards, 320_000).unwrap()[0], 4);
    ruf(&mut b, 1, 320_000, &[0]);
    assert_eq!(b.pending(1), 20480);
    ende(k);
    ruf(&mut b, 1, 320_001, &[14]);
    assert_eq!(ruf(&mut b, 3, 320_002, &[10, 1, 20480])[0], 0);
    drop(b);
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(b.rest(GROSS, 320_003, 1000), 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn ein_server_nur_einmal() {
    let d = ordner("doppelt");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 2, 0, &[10, 2, 100])[0], 0);
    assert_eq!(ruf(&mut b, 2, 0, &[11, k.id().into()])[0], 1);
    ende(k);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn warm_sofort_wieder_nutzbar_bis_zu_hitze_oder_platzbedarf() {
    let d = ordner("warm");
    let mut b = Buch::open(&d).unwrap();
    let _guard = acquire(&d, 1).unwrap();
    let mut cards = karten();
    cards[1].temp = Some(68);
    assert_eq!(ruf(&mut b, 1, 0, &[2, 1, 20480, 1, 20480, 180_000])[0], 0);
    cards[1].free = 3520;
    assert_eq!(
        b.handle(1, [3, 0, 0, 0, 0, 0, 0, 0], &cards, 1).unwrap()[0],
        0
    );
    ruf(&mut b, 1, 2, &[4]);
    let resume = [7, 0, 0, 0, 0, 179_998, 0, 0];
    assert_eq!(b.handle(1, resume, &cards, 2).unwrap()[0], 0);
    ruf(&mut b, 1, 180_000, &[4]);
    let kurz = [7, 0, 0, 0, 0, 20_000, 0, 0];
    assert_eq!(ruf(&mut b, 1, 180_000, &kurz)[0], 3);
    cards[1].temp = Some(70);
    assert_eq!(b.handle(1, kurz, &cards, 180_000).unwrap()[0], 3);
    cards[1].temp = Some(61);
    assert_eq!(b.handle(1, kurz, &cards, 180_000).unwrap()[0], 3);
    cards[1].temp = Some(60);
    assert_eq!(b.handle(1, kurz, &cards, 180_000).unwrap()[0], 0);
    ruf(&mut b, 1, 200_000, &[4]);
    assert_eq!(
        b.handle(2, [10, 1, 20480, 0, 0, 0, 0, 0], &cards, 200_000)
            .unwrap()[0],
        2
    );
    assert_eq!(b.handle(1, kurz, &cards, 200_001).unwrap()[0], 3);
    ruf(&mut b, 1, 200_002, &[5]);
    assert_eq!(ruf(&mut b, 3, 200_004, &[10, 1, 20480])[0], 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn wartende_bleiben_in_reihenfolge_und_eilige_gehen_vor() {
    let d = ordner("folge14");
    let mut b = Buch::open(&d).unwrap();
    let a = bereit(&mut b, 1);
    let gross = [10, 1, 20480, 0, 0, 77, 2];
    let klein = [10, 1, 100, 0, 0, 77, 3];
    assert_eq!(ruf(&mut b, 2, 100, &gross)[0], 2);
    assert_eq!(ruf(&mut b, 3, 200, &klein)[0], 2);
    assert_eq!(ruf(&mut b, 4, 300, &gross)[0], 2);
    let _eilig = acquire(&d, 5).unwrap();
    assert_eq!(ruf(&mut b, 5, 400, &[2, 1, 9000, 42, 9000, 10, 1, 0])[0], 2);
    assert_eq!(ruf(&mut b, 1, 500, &[12, 1, 20000, 1000])[0], 4);
    ruf(&mut b, 5, 500, &[6]);
    ruf(&mut b, 1, 600, &[0]);
    ende(a);
    ruf(&mut b, 1, 601, &[14]);
    assert_eq!(ruf(&mut b, 3, 602, &klein)[0], 2);
    assert_eq!(ruf(&mut b, 2, 603, &gross)[0], 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[cfg(windows)]
#[test]
fn dienstende_allein_entsperrt_nicht() {
    let d = ordner("rechnerstart");
    let mut b = Buch::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    ruf(&mut b, 1, 1000, &[12, 1, 20000, 1000]);
    drop(b);
    ende(k);
    let mut b = Buch::open(&d).unwrap();
    b.reap().unwrap();
    assert_eq!(b.pending(1), 20480);
    drop(b);
    // Sitzung 0 und unklare Abfragen dürfen keinen Nachweis erzeugen.
    // Die Gegenprobe für den echten Wechsel steht in sitzungsnachweis.
    fs::remove_dir_all(d).unwrap()
}

/// Der Beleg nennt eine Sitzung, die es laut Windows nicht mehr gibt.
#[cfg(windows)]
#[test]
fn nur_belegter_sitzungswechsel_raeumt_verwaisten_platz() {
    let d = ordner("abmeldung");
    let mut b = Buch::open(&d).unwrap();
    let k = modellprozess();
    assert_eq!(ruf(&mut b, 1, 0, &[10, 0, 20480, 7168])[0], 0);
    let r = ruf(&mut b, 1, 0, &[11, k.id().into()]);
    assert_eq!(r[0], 0);
    let beleg = d.join(format!("sitzung-1-{}-{}", k.id(), r[1]));
    ruf(&mut b, 1, 1, &[12, 1, 20000, 1000]);
    drop(b);
    let (sid, zeit) = (0x7fff_fff0u32, 700i64);
    let text = format!("{sid} {zeit} {} {}", !sid, !zeit);
    fs::write(&beleg, &text).unwrap();
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(b.pending(1), 20480, "Server lebt");
    drop(b);
    ende(k);
    fs::write(&beleg, &text[..text.len() - 1]).unwrap();
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(b.pending(1), 20480, "Beleg beschädigt");
    drop(b);
    fs::write(&beleg, &text).unwrap();
    let mut b = Buch::open(&d).unwrap();
    assert_eq!(b.pending(1), 0);
    assert!(!b.rechnet(1));
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

/// Eine Stunde mit zwei konkurrierenden Projekten. Die Modellprozesse sind echt,
/// Uhr, 20 s Ladezeit und GPU-Arbeit werden in Sekunden simuliert.
fn stunde(takt: u64) -> ([u64; 2], u64) {
    let d = ordner(&format!("stunde-{takt}"));
    let mut b = Buch::open(&d).unwrap();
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
                    let mut k = k;
                    k.kill().unwrap();
                    k.wait().unwrap();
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
    assert!(erstes.is_some_and(|s| s <= 650));
    (rechenzeit, laden)
}

#[test]
fn stundenvergleich() {
    for takt in [1, 25, 60, 300] {
        let (zeit, laden) = stunde(takt);
        assert!(zeit[0] + zeit[1] + laden <= 3600);
        assert!(zeit[0] >= 600 && zeit[1] >= 600);
        assert!(laden < 2000);
    }
}

#[test]
fn diagnose_zaehlt_nur_entscheidungen_seit_start() {
    let dir = ordner("diagnose");
    let mut b = Buch::open(&dir).unwrap();
    assert_eq!(ruf(&mut b, 2, 0, &[16]), [0; 8]);
    assert_eq!(ruf(&mut b, 1, 0, &[13])[0], 1);
    let mut k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 0, &[12, 42, 500, 100])[0], 0);
    assert_eq!(ruf(&mut b, 1, 1, &[13])[0], 0);
    assert_eq!(ruf(&mut b, 2, 1, &[16]), [0, 1, 1, 1, 1, 1, 13, 1]);
    assert_eq!(ruf(&mut b, 1, 2, &[11, k.id() as u64])[0], 1);
    assert_eq!(ruf(&mut b, 2, 2, &[16]), [0, 1, 1, 1, 1, 2, 11, 8]);
    k.kill().unwrap();
    k.wait().unwrap();
    drop(b);
    let mut b = Buch::open(&dir).unwrap();
    assert_eq!(ruf(&mut b, 2, 3, &[16]), [0; 8]);
    drop(b);
    fs::remove_dir_all(dir).unwrap();
}
