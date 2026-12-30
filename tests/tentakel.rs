//! TENTAKEL am Blood-Dienst: am Buch mit vorgegebenen Messwerten und über die echte Leitung.
#[path = "blood/gegenprobe.rs"]
mod gegenprobe;
mod gemeinsam;
mod tentakel_r24;
use gemeinsam::*;
use gpuschlopf::{
    now,
    tentakel::{Leitung, Status, Statusleitung},
    Card, Client, Frame,
};
use interprocess::local_socket::{prelude::*, GenericNamespaced, Stream};
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
    process::Child,
    sync::{mpsc, Arc, Barrier, Mutex},
    thread,
    time::{Duration, Instant},
};
const FRIST: Duration = Duration::from_secs(3);
const BEGIN: Frame = [21, 7, 9, 91, 6000, 0, 0, 0];
const QUERY: Frame = [20, 7, 9, 0, 0, 0, 0, 0];
const STEP: Frame = [23, 7, 9, 1, 1000, 100, 0, 0];
const START: Frame = [24, 7, 9, 1, 0, 0, 0, 0];
const END: Frame = [26, 7, 9, 2, 111, 0, 0, 0];
const SEAL: Frame = [27, 7, 9, 0, 0, 0, 0, 0];
const CARD: Card = Card {
    bus: 1,
    uuid: 42,
    total: 8192,
    free: 7000,
    temp: Some(47),
    display: false,
    load: 0,
};
struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        Self(ordner("tentakel"))
    }
    fn book(&self) -> Buch {
        Buch::open(&self.0).unwrap()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Model(Child);
impl Model {
    fn new() -> Self {
        Self(modellprozess())
    }
    fn attach(&self) -> Frame {
        [22, 7, 9, u64::from(self.0.id()), 0, 0, 0, 0]
    }
}
impl Drop for Model {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn op(b: &mut Buch, id: u64, f: Frame) -> Frame {
    b.dispatch(id, f, &[CARD], now()).unwrap()
}
fn ask(b: &mut Buch) -> Status {
    Status::decode(7, Some(9), op(b, 222, QUERY)).unwrap()
}
fn active(b: &mut Buch) -> Model {
    let m = Model::new();
    for f in [BEGIN, m.attach(), STEP, START] {
        assert_eq!(op(b, 111, f)[0], 0);
    }
    m
}
#[test]
fn unknown_is_not_rejection() {
    let d = Dir::new();
    let mut b = d.book();
    let s = ask(&mut b);
    assert_eq!(
        (s.zustand, s.ressourcen_frei, s.ergebnis_verfuegbar),
        ("fehler", None, None)
    );
    assert_eq!(b.pending(1), 0);
    assert_eq!(op(&mut b, 111, SEAL)[0], 0);
    drop(b);
    let mut b = d.book();
    assert_eq!(ask(&mut b).auftragsstatus, Some("nicht_angenommen"));
    assert_eq!(op(&mut b, 111, BEGIN)[0], 5);
}
#[test]
fn lost_ack_before_window_and_restart() {
    let d = Dir::new();
    let mut b = d.book();
    assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    drop(b);
    let mut b = d.book();
    let s = ask(&mut b);
    assert_eq!(
        (s.auftragsstatus, s.ressourcen_frei),
        (Some("abgebrochen"), Some(true))
    );
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    assert_eq!(op(&mut b, 111, END)[0], 1);
}
#[test]
fn restart_during_work_no_double_start() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = active(&mut b);
    drop(b);
    let mut b = d.book();
    let s = ask(&mut b);
    assert_eq!(
        (s.auftragsstatus, s.ressourcen_frei),
        (Some("unbekannt"), Some(false))
    );
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    assert_eq!(op(&mut b, 222, SEAL)[0], 5);
    let mut wrong = END;
    wrong[4] = 222;
    assert_ne!(op(&mut b, 222, wrong)[0], 0);
    assert_eq!(op(&mut b, 222, END)[0], 0);
    assert_eq!(op(&mut b, 222, END)[0], 0);
    assert_eq!(ask(&mut b).ergebnis_verfuegbar, Some(true));
    drop(b);
    let mut b = d.book();
    assert_eq!(ask(&mut b).ergebnis_verfuegbar, Some(true));
}
#[test]
fn delayed_outcome_does_not_release_next_job() {
    let d = Dir::new();
    let mut b = d.book();
    let m = active(&mut b);
    op(&mut b, 111, [0; 8]);
    assert_eq!(ask(&mut b).zustand, "fehler");
    drop(m);
    let until = Instant::now() + FRIST;
    while b.pending(1) > 0 {
        b.reap().unwrap();
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    let mut other = BEGIN;
    other[2] = 10;
    assert_eq!(op(&mut b, 222, other)[0], 0);
    assert_eq!(op(&mut b, 333, END)[0], 0);
    assert_eq!(op(&mut b, 333, END)[0], 0);
    let mut cancel = END;
    cancel[3] = 0;
    assert_ne!(op(&mut b, 333, cancel)[0], 0);
    assert_eq!(b.pending(1), 6000);
    assert_eq!(ask(&mut b).ressourcen_frei, Some(true));
}
#[test]
fn own_window_and_multiple_steps() {
    let d = Dir::new();
    let mut b = d.book();
    let m = Model::new();
    assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
    assert_ne!(op(&mut b, 111, STEP)[0], 0);
    assert_eq!(op(&mut b, 111, m.attach())[0], 0);
    assert_eq!(op(&mut b, 111, STEP)[0], 0);
    assert_eq!(ask(&mut b).zustand, "eingeschraenkt");
    assert_ne!(op(&mut b, 222, START)[0], 0);
    assert_eq!(op(&mut b, 111, START)[0], 0);
    assert_eq!(ask(&mut b).zustand, "laeuft");
    let mut other = QUERY;
    other[1] = 8;
    assert_eq!(op(&mut b, 222, other)[4], 6);
    assert_eq!(op(&mut b, 111, [25, 7, 9, 1, 0, 0, 0, 0])[0], 0);
    assert_ne!(op(&mut b, 111, STEP)[0], 0);
    let mut next = STEP;
    next[3] = 2;
    let mut reply = op(&mut b, 111, next);
    if reply[0] == 3 {
        assert!(reply[1] <= 1);
        thread::sleep(Duration::from_millis(reply[1] + 1));
        reply = op(&mut b, 111, next);
    }
    assert_eq!(reply[0], 0);
    assert_ne!(op(&mut b, 111, START)[0], 0);
    assert_eq!(op(&mut b, 111, [24, 7, 9, 2, 0, 0, 0, 0])[0], 0);
    assert_eq!(op(&mut b, 111, END)[0], 0);
    let s = ask(&mut b);
    assert_eq!(
        (s.ressourcen_frei, s.ergebnis_verfuegbar, s.schritt),
        (Some(false), Some(true), 2)
    );
}
#[test]
fn corrupt_journal_fails_closed() {
    let d = Dir::new();
    op(&mut d.book(), 111, SEAL);
    let path = d.0.join("tentakel-v1.log");
    let mut bytes = fs::read(&path).unwrap();
    bytes[29] ^= 2;
    fs::write(&path, &bytes).unwrap();
    assert!(Buch::open(&d.0).is_err());
    fs::write(&path, &bytes[..35]).unwrap();
    assert!(Buch::open(&d.0).is_err());
}
#[test]
fn full_wire_concurrency() {
    let d = Dir::new();
    let _dienst = service(&d);
    let barrier = Arc::new(Barrier::new(9));
    let clients: Vec<_> = (1..=8)
        .map(|_| {
            let mut l = line(&d);
            let barrier = barrier.clone();
            thread::spawn(move || {
                barrier.wait();
                (l.aufruf(BEGIN).unwrap()[0], l)
            })
        })
        .collect();
    barrier.wait();
    let replies: Vec<_> = clients.into_iter().map(|j| j.join().unwrap()).collect();
    assert_eq!(replies.iter().filter(|(r, _)| *r == 0).count(), 1);
    assert_eq!(replies.iter().filter(|(r, _)| *r == 5).count(), 7);
    let mut l = line(&d);
    let mut foreign = BEGIN;
    foreign[1] = 8;
    assert_eq!(l.aufruf(foreign).unwrap()[0], 2);
    assert_eq!(l.status_v1(8, Some(9)).unwrap().grund, "belegt");
}
#[test]
fn full_wire_lifecycle() {
    let d = Dir::new();
    let _dienst = service(&d);
    let mut q = line(&d);
    let mut a = line(&d);
    for _ in 0..10 {
        assert_eq!(q.status_v1(7, None).unwrap().zustand, "bereit");
    }
    // Reine Statusabfragen zählen nicht als Messung und belegen nichts.
    let mut alt = Client::connect(&d.0).unwrap();
    assert_eq!(alt.bilanz(1).unwrap()[4], 1);
    assert_eq!(lage(&alt)[7], 0);
    let mut fertig = END;
    fertig[4] = a.sitzung;
    let m = Model::new();
    for f in [BEGIN, m.attach(), STEP, START] {
        assert_eq!(a.aufruf(f).unwrap()[0], 0);
    }
    assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "laeuft");
    assert_eq!(a.aufruf(fertig).unwrap()[0], 0);
    assert_eq!(q.status_v1(7, Some(9)).unwrap().grund, "freigabe_offen");
    drop(m);
    let until = Instant::now() + FRIST;
    while q.status_v1(7, Some(9)).unwrap().ressourcen_frei != Some(true) {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "bereit");
}
#[test]
fn cancel_and_empty_result_are_different() {
    for outcome in 0..=1 {
        let d = Dir::new();
        let mut b = d.book();
        let _m = active(&mut b);
        let mut r = END;
        r[3] = outcome;
        assert_eq!(op(&mut b, 111, r)[0], 0);
        let s = ask(&mut b);
        assert_eq!(
            s.auftragsstatus,
            Some(if outcome == 0 {
                "abgebrochen"
            } else {
                "abgeschlossen"
            })
        );
        assert_eq!(s.ergebnis_verfuegbar, Some(false));
        assert_eq!(s.ressourcen_frei, Some(false));
        assert_ne!(op(&mut b, 111, END)[0], 0);
    }
}
#[test]
fn offline_and_hot() {
    let d = Dir::new();
    let mut b = d.book();
    let status = [20, 7, 0, 0, 0, 0, 0, 0];
    assert_eq!(measured(&mut b, status, &[])[1], 4);
    for (temp, z) in [(60, 1), (61, 3), (69, 3), (70, 4), (79, 4)] {
        let c = Card {
            temp: Some(temp),
            ..CARD
        };
        assert_eq!(measured(&mut b, status, &[c])[1], z, "{temp} °C");
    }
    assert_eq!(b.pending(1), 0);
}
#[test]
fn abbruch_und_statusleitung() {
    let d = Dir::new();
    let _dienst = service(&d);
    let mut reader = Statusleitung::verbinden(&d.0).unwrap();
    assert_eq!(reader.status_v1(7, None).unwrap().zustand, "bereit");
    let mut l = Leitung::verbinden(&d.0).unwrap();
    assert_eq!(l.status_v1(7, None).unwrap().zustand, "bereit");
    assert_eq!(l.aufruf(BEGIN).unwrap()[0], 0);
    let mut other = Leitung::verbinden(&d.0).unwrap();
    assert_eq!(other.aufruf(BEGIN).unwrap()[0], 5);
    let session = l.sitzung;
    assert_eq!(l.aufruf([26, 7, 9, 0, session, 0, 0, 0]).unwrap()[0], 0);
    assert_eq!(
        reader.status_v1(7, Some(9)).unwrap().auftragsstatus,
        Some("abgebrochen")
    );
}
#[test]
fn whole_record_loss_detected() {
    let d = Dir::new();
    assert_eq!(op(&mut d.book(), 111, SEAL)[0], 0);
    let file = d.0.join("tentakel-v1.log");
    fs::write(&file, []).unwrap();
    assert!(Buch::open(&d.0).is_err());
    fs::remove_file(file).unwrap();
    assert!(Buch::open(&d.0).is_err());
}
#[test]
fn invalid_operation_no_side_effect() {
    let d = Dir::new();
    let mut b = d.book();
    for f in [
        [27, 7, 9, 0, 0, 0, 0, 1],
        [21, 0, 9, 91, 6000, 0, 0, 0],
        [21, 7, 0, 91, 6000, 0, 0, 0],
        [21, 7, 9, 0, 6000, 0, 0, 0],
    ] {
        assert_eq!(op(&mut b, 111, f)[0], 1);
    }
    assert_eq!(b.pending(1), 0);
    assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
}
#[test]
fn replace_model_only_after_exit_between_steps() {
    let d = Dir::new();
    let mut b = d.book();
    let first = active(&mut b);
    let second = Model::new();
    assert_ne!(op(&mut b, 111, second.attach())[0], 0);
    assert_eq!(op(&mut b, 111, [25, 7, 9, 1, 0, 0, 0, 0])[0], 0);
    assert_ne!(op(&mut b, 111, second.attach())[0], 0);
    drop(first);
    let deadline = Instant::now() + FRIST;
    loop {
        b.reap().unwrap();
        if op(&mut b, 111, second.attach())[0] == 0 {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ask(&mut b).schritt, 1);
    assert_eq!(op(&mut b, 111, STEP)[0], 1);
}

fn measured(b: &mut Buch, f: Frame, cards: &[Card]) -> Frame {
    b.dispatch(111, f, cards, now()).unwrap()
}
fn reserved(b: &mut Buch) -> Model {
    let m = Model::new();
    for f in [BEGIN, m.attach()] {
        assert_eq!(op(b, 111, f)[0], 0);
    }
    m
}
#[test]
fn p9_same_pci_changed_uuid() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    let changed = Card {
        uuid: CARD.uuid ^ (1_u128 << 100),
        ..CARD
    };
    let r = measured(&mut b, STEP, &[changed]);
    assert_ne!(r[0], 0, "Zusage nach Kartenwechsel {r:?}");
    assert_eq!(measured(&mut b, QUERY, &[changed])[1], 4);
    assert_eq!(ask(&mut b).schritt, 0);
}
#[test]
fn p9_no_temperature_status() {
    let d = Dir::new();
    let mut b = d.book();
    let missing = Card { temp: None, ..CARD };
    let r = measured(&mut b, [20, 7, 0, 0, 0, 0, 0, 0], &[missing]);
    assert_ne!(r[1], 1, "Bereit ohne Temperatur {r:?}");
    assert_ne!(measured(&mut b, BEGIN, &[missing])[0], 0);
    assert_eq!(b.pending(1), 0);
}
#[test]
fn p9_no_temperature_step() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    let r = measured(&mut b, STEP, &[Card { temp: None, ..CARD }]);
    assert_ne!(r[0], 0, "Rechenzeit ohne Temperatur {r:?}");
    assert_eq!(ask(&mut b).schritt, 0);
    assert_eq!(op(&mut b, 111, STEP)[0], 0);
}

#[test]
fn p9_wire_recheck_even_with_warm_cache() {
    let d = Dir::new();
    let device = Arc::new(Mutex::new(CARD));
    let sensor = device.clone();
    let _dienst = Dienst::neu(&d.0, move || vec![*sensor.lock().unwrap()]);
    let mut l = line(&d);
    let m = Model::new();
    assert_eq!(l.aufruf(BEGIN).unwrap()[0], 0);
    device.lock().unwrap().uuid = 43;
    assert_eq!(l.aufruf(m.attach()).unwrap()[0], 4);
    *device.lock().unwrap() = CARD;
    assert_eq!(l.aufruf(m.attach()).unwrap()[0], 0);
    device.lock().unwrap().temp = None;
    assert_eq!(l.aufruf(STEP).unwrap()[0], 4);
    assert_eq!(l.status_v1(7, Some(9)).unwrap().zustand, "fehler");
    *device.lock().unwrap() = CARD;
    assert_eq!(l.aufruf(STEP).unwrap()[0], 0);
    device.lock().unwrap().uuid = 77;
    assert_eq!(l.aufruf(START).unwrap()[0], 4);
    assert_eq!(l.aufruf([26, 7, 9, 0, l.sitzung, 0, 0, 0]).unwrap()[0], 0);
}
#[test]
fn p9_other_card_cannot_mask_loss() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    let other = Card {
        bus: 2,
        uuid: 99,
        ..CARD
    };
    for bad in [
        Card { uuid: 0, ..CARD },
        Card { uuid: 43, ..CARD },
        Card { temp: None, ..CARD },
        Card {
            temp: Some(70),
            ..CARD
        },
        Card { total: 0, ..CARD },
    ] {
        let cards = [bad, other];
        assert_eq!(measured(&mut b, QUERY, &cards)[1], 4);
        assert_eq!(measured(&mut b, STEP, &cards)[0], 4);
    }
    assert_eq!(ask(&mut b).schritt, 0);
    assert_eq!(measured(&mut b, STEP, &[other, CARD])[0], 0);
}
#[test]
fn p9_choose_only_measured_card() {
    let d = Dir::new();
    let mut b = d.book();
    let other = Card {
        bus: 2,
        uuid: 99,
        load: 92,
        ..CARD
    };
    let cards = [Card { temp: None, ..CARD }, other];
    let r = measured(&mut b, BEGIN, &cards);
    assert_eq!((r[0], r[1], r[5]), (0, 2, 99));
}
#[test]
fn p9_duplicate_identity_no_grant() {
    for duplicate in [Card { bus: 2, ..CARD }, Card { uuid: 5, ..CARD }] {
        let d = Dir::new();
        let mut b = d.book();
        assert_eq!(measured(&mut b, BEGIN, &[CARD, duplicate])[0], 4);
        assert_eq!(b.pending(1) + b.pending(2), 0);
    }
}
#[test]
fn p9_lost_sensor_during_work_allows_cleanup() {
    let d = Dir::new();
    let mut b = d.book();
    let m = active(&mut b);
    let bad = [Card { temp: None, ..CARD }];
    let status = Status::decode(7, Some(9), measured(&mut b, QUERY, &bad)).unwrap();
    assert_eq!(
        (
            status.zustand,
            status.auftragsstatus,
            status.ressourcen_frei
        ),
        ("fehler", Some("laeuft"), Some(false))
    );
    assert_eq!(measured(&mut b, [25, 7, 9, 1, 0, 0, 0, 0], &bad)[0], 0);
    let mut step = STEP;
    step[3] = 2;
    assert_eq!(measured(&mut b, step, &bad)[0], 4);
    assert_eq!(measured(&mut b, [26, 7, 9, 0, 111, 0, 0, 0], &bad)[0], 0);
    assert_eq!(ask(&mut b).ressourcen_frei, Some(false));
    drop(m);
    let until = Instant::now() + FRIST;
    while b.pending(1) > 0 {
        b.reap().unwrap();
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    assert_eq!(ask(&mut b).ressourcen_frei, Some(true));
}
#[test]
fn p9_temp_threshold_and_moved_device() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    for c in [
        Card { bus: 2, ..CARD },
        Card {
            temp: Some(61),
            ..CARD
        },
        Card {
            temp: Some(69),
            ..CARD
        },
        Card {
            temp: Some(70),
            ..CARD
        },
        Card {
            temp: Some(85),
            ..CARD
        },
    ] {
        assert_ne!(measured(&mut b, STEP, &[c])[0], 0);
    }
    assert_eq!(
        measured(
            &mut b,
            STEP,
            &[Card {
                temp: Some(60),
                ..CARD
            }]
        )[0],
        0
    );
}

#[test]
fn wiederanlauf_in_jeder_schrittphase() {
    for phase in 23..=25 {
        let d = Dir::new();
        let mut b = d.book();
        let _m = reserved(&mut b);
        assert_eq!(op(&mut b, 111, STEP)[0], 0);
        let path = d.0.join("tentakel-v1.log");
        let before = fs::read(&path).unwrap();
        if phase >= 24 {
            assert_eq!(op(&mut b, 111, START)[0], 0);
            assert_eq!(ask(&mut b).zustand, "laeuft");
        }
        if phase == 25 {
            assert_eq!(op(&mut b, 111, [25, 7, 9, 1, 0, 0, 0, 0])[0], 0);
            assert_eq!(ask(&mut b).auftragsstatus, Some("wartet"));
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        drop(b);
        let mut b = d.book();
        let s = ask(&mut b);
        assert_eq!(
            (
                s.schritt,
                s.auftragsstatus,
                s.ergebnis_verfuegbar,
                s.ressourcen_frei
            ),
            (1, Some("unbekannt"), None, Some(false))
        );
        assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
        assert_ne!(op(&mut b, 111, STEP)[0], 0);
        assert_eq!(op(&mut b, 222, END)[0], 0);
        drop(b);
        let s = ask(&mut d.book());
        assert_eq!(
            (s.schritt, s.auftragsstatus, s.ergebnis_verfuegbar),
            (1, Some("abgeschlossen"), Some(true))
        );
    }
}
#[test]
fn neue_schrittnummer_vor_zusage_dauerhaft() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = active(&mut b);
    assert_eq!(op(&mut b, 111, [25, 7, 9, 1, 0, 0, 0, 0])[0], 0);
    thread::sleep(Duration::from_millis(2));
    assert_eq!(op(&mut b, 111, [23, 7, 9, 2, 1000, 100, 0, 0])[0], 0);
    drop(b);
    let mut b = d.book();
    let s = ask(&mut b);
    assert_eq!((s.schritt, s.auftragsstatus), (2, Some("unbekannt")));
    assert_ne!(op(&mut b, 111, [23, 7, 9, 2, 1000, 100, 0, 0])[0], 0);
}
#[test]
fn legacy_and_read_only_share_state() {
    let d = Dir::new();
    let _dienst = service(&d);
    // Falscher Gruß: Der Dienst legt auf.
    assert!(Draht::neu(&d, [0, 5, 2, 0, 0, 0, 0, 0]).lesen().is_err());
    let mut a = Draht::neu(&d, [0, 5, 1, 0, 0, 0, 0, 0]);
    let g = a.lesen().unwrap();
    assert_eq!((g[0], g[1], &g[4..]), (0, 5, &[1, 0, 0, 0][..]));
    let mut l = Draht::neu(&d, [0, 5, 1, 1, 0, 1, 0, 0]);
    let r = l.lesen().unwrap();
    assert_eq!((r[2], &r[4..]), (g[2], &[1, 1, 0, 1][..]));
    assert_ne!(r[3], g[3]);
    for op in [21, 22, 23, 24, 25, 26, 27, 10, 2] {
        let mut f = BEGIN;
        f[0] = op;
        assert_eq!(l.ruf(f)[0], 1);
    }
    let bereit = Status::decode(7, None, l.ruf([20, 7, 0, 0, 0, 0, 0, 0])).unwrap();
    assert_eq!(bereit.zustand, "bereit");
    assert_eq!(a.ruf([10, 1, 100, 0, 0, 0, 0, 0])[0], 1);
    assert_eq!(a.ruf(BEGIN)[0], 0);
    let s = Status::decode(7, Some(9), l.ruf(QUERY)).unwrap();
    assert_eq!(s.auftragsstatus, Some("wartet"));
    drop(l);
    assert_eq!(a.ruf(QUERY)[4], 2);
}
#[test]
fn missing_marker_blocks_replay() {
    let d = Dir::new();
    assert_eq!(op(&mut d.book(), 111, SEAL)[0], 0);
    let mark = d.0.join("tentakel-v1.stand");
    fs::remove_file(&mark).unwrap();
    assert!(Buch::open(&d.0).is_err());
    assert!(!mark.exists());
}
#[test]
fn invalid_tail_never_advances_marker() {
    let d = Dir::new();
    assert_eq!(op(&mut d.book(), 111, SEAL)[0], 0);
    let mark = d.0.join("tentakel-v1.stand");
    let log = d.0.join("tentakel-v1.log");
    let row = fs::read(&log).unwrap();
    for extra in [vec![0; 64], row.clone(), vec![1; 63]] {
        fs::write(&log, [row.clone(), extra].concat()).unwrap();
        assert!(Buch::open(&d.0).is_err());
        assert_eq!(fs::read(&mark).unwrap(), 64u64.to_le_bytes());
    }
}
#[test]
fn valid_tail_is_retained_and_sealed() {
    let d = Dir::new();
    assert_eq!(op(&mut d.book(), 111, SEAL)[0], 0);
    let mark = d.0.join("tentakel-v1.stand");
    fs::write(&mark, 0u64.to_le_bytes()).unwrap();
    assert_eq!(op(&mut d.book(), 333, BEGIN)[0], 5);
    assert_eq!(fs::read(&mark).unwrap(), 64u64.to_le_bytes());
}
#[test]
fn live_truncation_cannot_reduce_marker() {
    let d = Dir::new();
    let mut b = d.book();
    for j in 1..=3 {
        assert_eq!(op(&mut b, 111, [27, 7, j, 0, 0, 0, 0, 0])[0], 0);
    }
    fs::write(d.0.join("tentakel-v1.log"), []).unwrap();
    assert!(b.dispatch(111, SEAL, &[CARD], now()).is_err());
    drop(b);
    assert_eq!(
        fs::read(d.0.join("tentakel-v1.stand")).unwrap(),
        192u64.to_le_bytes()
    );
    assert!(Buch::open(&d.0).is_err());
}
#[test]
fn abrupt_exit_after_grant() {
    let d = Dir::new();
    let mut b = d.book();
    assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
    b.abschiessen();
    let mut b = d.book();
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    assert_eq!(ask(&mut b).auftragsstatus, Some("abgebrochen"));
}
/// Rohe Rahmen ohne die Prüfungen der Bibliothek.
struct Draht(Stream);
impl Draht {
    fn neu(d: &Dir, gruss: Frame) -> Self {
        let name = fs::read_to_string(d.0.join("adresse")).unwrap();
        let s = Stream::connect(name.to_ns_name::<GenericNamespaced>().unwrap()).unwrap();
        let mut s = Self(s);
        s.senden(gruss).unwrap();
        s
    }
    fn senden(&mut self, f: Frame) -> io::Result<()> {
        let b: Vec<u8> = f.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.0.write_all(&b)
    }
    fn lesen(&mut self) -> io::Result<Frame> {
        let mut b = [0; 64];
        self.0.read_exact(&mut b)?;
        Ok(std::array::from_fn(|i| {
            u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap())
        }))
    }
    fn ruf(&mut self, f: Frame) -> Frame {
        self.senden(f).unwrap();
        self.lesen().unwrap()
    }
}
fn service(d: &Dir) -> Dienst {
    Dienst::neu(&d.0, || vec![CARD])
}
fn line(d: &Dir) -> Leitung {
    Leitung::verbinden(&d.0).unwrap()
}
/// Jede Protokollversion nimmt nur ihre eigenen Aufrufe an.
#[test]
fn version_begrenzt_aufrufe() {
    let d = Dir::new();
    let _dienst = service(&d);
    let mut alt = Draht::neu(&d, [0, 3, 0, 0, 0, 0, 0, 0]);
    let mut neu = Draht::neu(&d, [0, 4, 0, 0, 0, 0, 0, 0]);
    assert_eq!(alt.lesen().unwrap()[1], 3);
    assert_eq!(neu.lesen().unwrap()[1], 4);
    let mut t = Draht::neu(&d, [0, 5, 1, 1, 0, 0, 0, 0]);
    assert_eq!(t.lesen().unwrap()[1], 5);
    let diagnose = [16, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(t.ruf(diagnose), [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(alt.ruf(diagnose), [0; 8]);
    assert_eq!(alt.ruf([1, 0, 0, 0, 0, 0, 0, 0])[0], 0);
    for op in [10, 11, 12, 13, 14, 17, 20, 21, 27, u64::MAX] {
        assert_eq!(
            alt.ruf([op, 1, 100, 0, 0, 0, 0, 0]),
            [1, 0, 0, 0, 0, 0, 0, 0]
        );
    }
    for op in [1, 2, 9, 14, 15, 16, 20, 21, 27, u64::MAX] {
        assert_eq!(
            neu.ruf([op, 1, 100, 0, 0, 0, 0, 0]),
            [1, 0, 0, 0, 0, 0, 0, 0]
        );
    }
    assert_eq!(neu.ruf([10, 1, 100, 0, 0, 0, 0, 0])[0], 0);
    assert_eq!(alt.ruf(diagnose), [0, 1, 0, 0, 0, 0, 0, 0]);
}
/// Der Treiber wartet erst auf `weiter` und meldet jeden Beginn.
fn gebremst(d: &Dir) -> (Dienst, mpsc::Receiver<()>, mpsc::Sender<u64>) {
    let (beginn, beginne) = mpsc::channel();
    let (weiter, warten) = mpsc::channel();
    let mut erste = true;
    let dienst = Dienst::neu(&d.0, move || {
        if std::mem::take(&mut erste) {
            return vec![CARD];
        }
        let _ = beginn.send(());
        let free = warten.recv().unwrap_or(0);
        vec![Card { free, ..CARD }]
    });
    (dienst, beginne, weiter)
}
#[test]
fn sensor_blockiert_keine_buchung() {
    let d = Dir::new();
    let (_dienst, beginne, weiter) = gebremst(&d);
    let mut a = Client::connect(&d.0).unwrap();
    let mut b = Client::connect(&d.0).unwrap();
    weiter.send(7000).unwrap();
    assert_eq!(a.reserve(1, 1000, 1, 2000).unwrap()[0], 0);
    beginne.recv().unwrap();
    let t = thread::spawn(move || b.refresh().unwrap()[0]);
    beginne.recv_timeout(FRIST).unwrap();
    // Der Treiber arbeitet noch, die Freigabe kommt trotzdem sofort.
    assert_eq!(a.release().unwrap()[0], 0);
    assert_eq!(lage(&a)[7], 0);
    assert!(!t.is_finished());
    weiter.send(6500).unwrap();
    assert_eq!(t.join().unwrap(), 0);
    assert_eq!(lage(&a)[4], 6500);
}
#[test]
fn vorabmessung_ersetzt_keine_frische_abfrage() {
    let d = Dir::new();
    let (_dienst, beginne, weiter) = gebremst(&d);
    let mut a = Client::connect(&d.0).unwrap();
    let mut b = Client::connect(&d.0).unwrap();
    for free in [7000, 6000] {
        weiter.send(free).unwrap();
    }
    assert_eq!(a.reserve(1, 1000, 1, 2000).unwrap()[0], 0);
    assert_eq!(a.occupied().unwrap()[0], 0);
    for _ in 0..2 {
        beginne.recv().unwrap();
    }
    thread::sleep(Duration::from_millis(230));
    assert_eq!(a.warm().unwrap()[0], 0);
    // Die vorgezogene Messung läuft, die frische Abfrage bekommt eine eigene.
    beginne.recv_timeout(FRIST).unwrap();
    let t = thread::spawn(move || b.refresh().unwrap()[0]);
    thread::sleep(Duration::from_millis(100));
    weiter.send(5000).unwrap();
    beginne.recv_timeout(FRIST).unwrap();
    assert!(!t.is_finished());
    assert_eq!(lage(&a)[4], 6000);
    weiter.send(5500).unwrap();
    assert_eq!(t.join().unwrap(), 0);
    assert_eq!(lage(&a)[4], 5500);
    assert!(beginne.try_recv().is_err());
}
