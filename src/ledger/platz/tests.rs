use super::*;
use std::process::{Child, Command, Stdio};

const GROSS: u64 = 1;
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("platz-{name}-{}-{}", std::process::id(), now()));
    fs::create_dir(&d).unwrap();
    d
}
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
/// Wartet auf seine Eingabe, wie der Aufseher des Ollama-Servers.
fn modellprozess() -> Child {
    Command::new(if cfg!(windows) { "findstr" } else { "cat" })
        .args(cfg!(windows).then_some("x"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}
fn ende(mut k: Child) {
    #[cfg(windows)]
    let gruppe = prozess::start(k.id())
        .ok()
        .flatten()
        .and_then(|t| baum::Baum::wieder(k.id(), t).ok());
    k.kill().unwrap();
    k.wait().unwrap();
    #[cfg(windows)]
    if let Some(job) = gruppe {
        let start = std::time::Instant::now();
        while !job.leer() {
            assert!(
                start.elapsed() < std::time::Duration::from_secs(5),
                "Gruppe noch belegt"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
fn ruf(b: &mut Ledger, id: u64, t: u64, r: &[u64]) -> Frame {
    let mut f = [0; 8];
    f[..r.len()].copy_from_slice(r);
    b.handle(id, f, &karten(), t).unwrap()
}
/// Platz samt laufendem Modellprozess.
fn bereit(b: &mut Ledger, id: u64) -> Child {
    let k = modellprozess();
    assert_eq!(ruf(b, id, 0, &[10, 0, 20480, 7168])[0], 0);
    assert_eq!(ruf(b, id, 0, &[11, k.id() as u64])[0], 0);
    k
}

#[test]
fn groesse_und_karte() {
    let d = dir("wahl");
    let mut b = Ledger::open(&d).unwrap();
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
    let d = dir("zeit");
    let mut b = Ledger::open(&d).unwrap();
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
    let mut b = Ledger::open(&d).unwrap();
    assert!(!b.budget.fits(GROSS, frei - 1, 10_000));
    assert!(b.budget.fits(GROSS, frei, 10_000));
    ende(k);
    b.platz_abgleichen(frei).unwrap();
    assert_eq!(b.pending(1), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn absturz_haelt_speicher_und_zeit_bis_zum_prozessende() {
    let d = dir("absturz");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 60_000, 1])[0], 0);
    ruf(&mut b, 1, 2000, &[0]);
    // Der Treiber meldet weiter alles frei, weil das Modell erst noch lädt.
    for neustart in [false, true] {
        if neustart {
            drop(b);
            b = Ledger::open(&d).unwrap();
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
    let d = dir("folge");
    let mut b = Ledger::open(&d).unwrap();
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
    assert_eq!(platz::laden(&d).unwrap().len(), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn eiliger_auftrag_geht_vor() {
    let d = dir("eilig");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    b.plan.submit(5, [2, 1, 9000, 42, 9000, 10, 1, 0], 1000);
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 1000, 1])[0], 4);
    assert_eq!(ruf(&mut b, 2, 1000, &[10, 1, 1000])[0], 4);
    assert_eq!(ruf(&mut b, 1, 32_000, &[12, GROSS, 1000, 1])[0], 0);
    ende(k);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn dienstausfall_schenkt_keine_zeit() {
    let d = dir("ausfall");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1000, &[12, GROSS, 60_000, 1])[0], 0);
    // Seit 170 s rechnet das Modell, der Dienst war zwischendurch weg.
    let mut p = b.plaetze[&1];
    p.uhr -= 170_000;
    b.platz_sichern(1, p).unwrap();
    drop(b);
    let mut b = Ledger::open(&d).unwrap();
    assert!(b.tick() >= 171_000);
    ende(k);
    let t = b.tick() + 5000;
    b.platz_abgleichen(t).unwrap();
    assert!((1..=5000).contains(&b.budget.rest(GROSS, t, 92_000)));
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn unvollstaendige_letzte_buchung_und_kompaktierung() {
    let d = dir("journal");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 1, 1, &[12, GROSS, 92000, 1])[0], 0);
    b.platzbuch.write_all(&[0; 31]).unwrap();
    drop(b);
    let mut b = Ledger::open(&d).unwrap();
    assert_eq!(b.platzbuch.metadata().unwrap().len(), 64);
    assert!(b.rechnet(GROSS));
    assert_eq!(b.pending(1), 20480);
    ende(k);
    b.reap().unwrap();
    drop(b);
    let b = Ledger::open(&d).unwrap();
    assert_eq!(b.pending(1), 0);
    assert_eq!(b.platzbuch.metadata().unwrap().len(), 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn zwei_projekte_teilen_modellzeit_ueber_karten() {
    let d = dir("wechsel");
    let mut b = Ledger::open(&d).unwrap();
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
    let d = dir("wechsel300");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    let mut cards = karten();
    cards[1].temp = Some(69);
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
    cards[1].temp = Some(69);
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
    let b = Ledger::open(&d).unwrap();
    assert_eq!(b.budget.rest(GROSS, 320_003, 1000), 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn ein_server_nur_einmal() {
    let d = dir("doppelt");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    assert_eq!(ruf(&mut b, 2, 0, &[10, 2, 100])[0], 0);
    assert_eq!(ruf(&mut b, 2, 0, &[11, k.id().into()])[0], 1);
    ende(k);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn warm_sofort_wieder_nutzbar_bis_zu_hitze_oder_platzbedarf() {
    let d = dir("warm");
    let mut b = Ledger::open(&d).unwrap();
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
    cards[1].temp = Some(69);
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

#[path = "stunde.rs"]
mod stunde;

#[test]
fn wartende_bleiben_in_reihenfolge_und_eilige_gehen_vor() {
    let d = dir("folge14");
    let mut b = Ledger::open(&d).unwrap();
    let a = bereit(&mut b, 1);
    let gross = [10, 1, 20480, 0, 0, 77, 2];
    let klein = [10, 1, 100, 0, 0, 77, 3];
    assert_eq!(ruf(&mut b, 2, 100, &gross)[0], 2);
    assert_eq!(ruf(&mut b, 3, 200, &klein)[0], 2);
    assert_eq!(ruf(&mut b, 4, 300, &gross)[0], 2);
    assert_eq!(b.plan.first_place(1, 300), Some([77, 2]));
    assert_eq!(b.plan.first_place(2, 300), None);
    b.plan.submit(5, [2, 1, 9000, 42, 9000, 10, 1, 0], 400);
    assert_eq!(ruf(&mut b, 1, 500, &[12, 1, 20000, 1000])[0], 4);
    b.plan.cancel(5);
    ruf(&mut b, 1, 600, &[0]);
    ende(a);
    ruf(&mut b, 1, 601, &[14]);
    assert_eq!(ruf(&mut b, 3, 602, &klein)[0], 2);
    assert_eq!(ruf(&mut b, 2, 603, &gross)[0], 0);
    assert_eq!(b.plan.first_place(1, 604), Some([77, 3]));
    assert_eq!(b.plan.first_place(1, 66_000), None);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}

#[cfg(windows)]
#[test]
fn dienstende_allein_entsperrt_nicht() {
    let d = dir("rechnerstart");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    ruf(&mut b, 1, 1000, &[12, 1, 20000, 1000]);
    drop(b);
    ende(k);
    let mut b = Ledger::open(&d).unwrap();
    b.reap().unwrap();
    assert_eq!(b.pending(1), 20480);
    drop(b);
    // Sitzung 0 und unklare Abfragen dürfen keinen Nachweis erzeugen.
    // Die Gegenprobe für den echten Wechsel steht in sitzungsnachweis.
    fs::remove_dir_all(d).unwrap()
}

#[test]
fn nur_belegter_sitzungswechsel_raeumt_verwaisten_platz() {
    let d = dir("abmeldung");
    let mut b = Ledger::open(&d).unwrap();
    let k = bereit(&mut b, 1);
    let id = k.id();
    let start = b.plaetze[&1].start;
    ruf(&mut b, 1, 1, &[12, 1, 20000, 1000]);
    b.alte_sitzungen(|_, _, _, _| panic!("Job vorhanden"))
        .unwrap();
    b.baeume.clear();
    b.alte_sitzungen(|_, _, _, _| panic!("Server lebt"))
        .unwrap();
    ende(k);
    b.alte_sitzungen(|_, _, _, _| false).unwrap();
    assert_eq!(b.pending(1), 20480);
    b.alte_sitzungen(|dir, n, pid, seit| dir == d && n == 1 && pid == id && seit == start)
        .unwrap();
    assert_eq!(b.pending(1), 0);
    drop(b);
    let b = Ledger::open(&d).unwrap();
    assert!(!b.rechnet(1));
    assert_eq!(b.pending(1), 0);
    drop(b);
    fs::remove_dir_all(d).unwrap()
}
