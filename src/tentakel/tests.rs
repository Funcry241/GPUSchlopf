use super::*;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Barrier, Mutex};
static SEQ: AtomicU64 = AtomicU64::new(0);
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
        let d = std::env::temp_dir().join(format!(
            "tentakel-{}-{}-{}",
            std::process::id(),
            now(),
            SEQ.fetch_add(1, SeqCst)
        ));
        fs::create_dir(&d).unwrap();
        Self(d)
    }
    fn book(&self) -> ledger::Ledger {
        ledger::Ledger::open(&self.0).unwrap()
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
        Self(
            Command::new(if cfg!(windows) { "findstr" } else { "cat" })
                .args(cfg!(windows).then_some("x"))
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        )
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
fn op(b: &mut ledger::Ledger, id: u64, f: Frame) -> Frame {
    b.dispatch(id, f, &[CARD], now()).unwrap()
}
fn ask(b: &mut ledger::Ledger) -> Status {
    Status::decode(7, Some(9), op(b, 222, QUERY)).unwrap()
}
fn active(b: &mut ledger::Ledger) -> Model {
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
    assert!(ledger::Ledger::open(&d.0).is_err());
    fs::write(&path, &bytes[..35]).unwrap();
    assert!(ledger::Ledger::open(&d.0).is_err());
}
#[test]
fn malformed_status_and_version() {
    for f in [
        [0; 8],
        [0, 2, 5, 5000, 0, 2, 2, 0],
        [0, 1, 1, 5000, 6, 2, 2, 0],
        [0, 1, 1, 6000, 0, 2, 2, 0],
    ] {
        assert!(Status::decode(7, None, f).is_err());
    }
    for op in 20..=27 {
        assert!(!erlaubt(4, op) && erlaubt(5, op));
    }
    assert!(!erlaubt(5, 10));
}
struct Duplex(io::PipeReader, io::PipeWriter);
impl Read for Duplex {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}
impl Write for Duplex {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.1.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.1.flush()
    }
}
fn pipes() -> (Duplex, Duplex) {
    let (a, b) = io::pipe().unwrap();
    let (c, d) = io::pipe().unwrap();
    (Duplex(a, d), Duplex(c, b))
}
fn service(d: &Dir) -> Shared {
    service_with_card(d, Arc::new(Mutex::new(CARD)))
}
fn service_with_card(d: &Dir, device: Arc<Mutex<Card>>) -> Shared {
    let (sensor, requests) = mpsc::sync_channel(1);
    let core = Arc::new(Mutex::new(Core {
        sensor,
        book: d.book(),
        map: MmapMut::map_anon(SIZE).unwrap(),
        cards: vec![CARD],
        stamp: now(),
        voraus: false,
        sampled: None,
        pending: Vec::new(),
        failed: false,
    }));
    let weak = Arc::downgrade(&core);
    thread::spawn(move || {
        while requests.recv().is_ok() {
            if let Some(c) = weak.upgrade() {
                c.lock()
                    .unwrap()
                    .measured(now(), Instant::now(), vec![*device.lock().unwrap()])
                    .unwrap();
            }
        }
    });
    core
}
fn line(core: &Shared, id: u64) -> Leitung {
    let (a, b) = pipes();
    let core = core.clone();
    thread::spawn(move || peer(b, id, 77, core).unwrap());
    Leitung::open(HELLO, || Ok(a)).unwrap()
}
#[test]
fn full_wire_concurrency() {
    let d = Dir::new();
    let core = service(&d);
    let barrier = Arc::new(Barrier::new(9));
    let clients: Vec<_> = (1..=8)
        .map(|id| {
            let mut l = line(&core, id);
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
    let mut l = line(&core, 99);
    let mut foreign = BEGIN;
    foreign[1] = 8;
    assert_eq!(l.aufruf(foreign).unwrap()[0], 2);
    assert_eq!(l.status_v1(8, Some(9)).unwrap().grund, "belegt");
}
#[test]
fn full_wire_lifecycle() {
    let d = Dir::new();
    let core = service(&d);
    let mut q = line(&core, 200);
    let mut a = line(&core, 111);
    for _ in 0..10 {
        assert_eq!(q.status_v1(7, None).unwrap().zustand, "bereit");
    }
    assert_eq!(core.lock().unwrap().book.plan.bilanz(1)[4], 0);
    assert_eq!(core.lock().unwrap().book.pending(1), 0);
    let m = Model::new();
    for f in [BEGIN, m.attach(), STEP, START] {
        assert_eq!(a.aufruf(f).unwrap()[0], 0);
    }
    assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "laeuft");
    assert_eq!(a.aufruf(END).unwrap()[0], 0);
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
fn invalid_version_and_timeout_quarantine() {
    let d = Dir::new();
    let core = service(&d);
    let (mut a, b) = pipes();
    thread::spawn(move || peer(b, 555, 77, core).unwrap());
    write(&mut a, [0, 5, 2, 0, 0, 0, 0, 0]).unwrap();
    assert!(read(&mut a).is_err());
    let (a, mut b) = pipes();
    let t = thread::spawn(move || {
        assert_eq!(read(&mut b).unwrap(), HELLO);
        write(&mut b, [0, 5, 77, 111, 1, 1, 0, 0]).unwrap();
        read(&mut b).unwrap();
        thread::sleep(Duration::from_millis(70));
        let _ = write(&mut b, [0; 8]);
    });
    let mut l = Leitung::open(HELLO, || Ok(a)).unwrap();
    assert!(l.status(7, None, Duration::from_millis(10)).is_err());
    assert!(l.aufruf(BEGIN).is_err());
    t.join().unwrap();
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
    for (cards, z) in [
        (vec![], 4),
        (
            vec![Card {
                temp: Some(79),
                ..CARD
            }],
            3,
        ),
        (vec![CARD], 1),
    ] {
        let r = b
            .dispatch(111, [20, 7, 0, 0, 0, 0, 0, 0], &cards, 0)
            .unwrap();
        assert_eq!(r[1], z);
    }
    assert_eq!(b.pending(1), 0);
}
#[test]
fn abrupt_exit_after_grant() {
    const ENV: &str = "TENTAKEL_TEST_CHILD_DIR";
    if let Some(dir) = std::env::var_os(ENV) {
        let mut b = ledger::Ledger::open(Path::new(&dir)).unwrap();
        assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
        std::process::exit(42);
    }
    let d = Dir::new();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tentakel::tests::abrupt_exit_after_grant"])
        .env(ENV, &d.0)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    let mut b = d.book();
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    assert_eq!(ask(&mut b).auftragsstatus, Some("abgebrochen"));
}
#[cfg(windows)]
#[test]
fn windows_named_pipe() {
    let d = Dir::new();
    let dir = d.0.clone();
    thread::spawn(move || serve(dir, || vec![CARD]).unwrap());
    let deadline = Instant::now() + FRIST;
    while !fs::read(d.0.join("adresse")).is_ok_and(|s| !s.is_empty()) {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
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
    assert!(ledger::Ledger::open(&d.0).is_err());
    fs::remove_file(file).unwrap();
    assert!(ledger::Ledger::open(&d.0).is_err());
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

fn measured(b: &mut ledger::Ledger, f: Frame, cards: &[Card]) -> Frame {
    b.dispatch(111, f, cards, now()).unwrap()
}
fn reserved(b: &mut ledger::Ledger) -> Model {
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
    let core = service_with_card(&d, device.clone());
    let mut l = line(&core, 111);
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
    assert_eq!(l.aufruf([26, 7, 9, 0, 111, 0, 0, 0]).unwrap()[0], 0);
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
                temp: Some(69),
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
    let core = service(&d);
    let (mut a, b) = pipes();
    let old = core.clone();
    thread::spawn(move || peer(b, 111, 77, old).unwrap());
    write(&mut a, OLD).unwrap();
    assert_eq!(read(&mut a).unwrap(), [0, 5, 77, 111, 1, 0, 0, 0]);
    let (x, y) = pipes();
    thread::spawn(move || peer(y, 222, 77, core).unwrap());
    let mut l = Statusleitung(Leitung::open(READ_ONLY, || Ok(x)).unwrap());
    assert_eq!(l.generation(), 77);
    for op in 21..=27 {
        let mut f = BEGIN;
        f[0] = op;
        assert_eq!(l.0.aufruf(f).unwrap()[0], 1);
    }
    assert_eq!(l.status_v1(7, None).unwrap().zustand, "bereit");
    write(&mut a, BEGIN).unwrap();
    assert_eq!(read(&mut a).unwrap()[0], 0);
    assert_eq!(
        l.status_v1(7, Some(9)).unwrap().auftragsstatus,
        Some("wartet")
    );
    drop(l);
    write(&mut a, QUERY).unwrap();
    assert_eq!(read(&mut a).unwrap()[4], 2);
}
#[test]
fn reject_downgrade_and_wrong_mode() {
    for reply in [[0, 5, 77, 111, 1, 0, 0, 0], [0, 5, 77, 111, 1, 1, 0, 0]] {
        let (a, mut b) = pipes();
        thread::spawn(move || {
            assert_eq!(read(&mut b).unwrap(), READ_ONLY);
            write(&mut b, reply).unwrap();
        });
        assert!(Leitung::open(READ_ONLY, || Ok(a)).is_err());
    }
}
#[test]
fn malformed_status_closes_reader() {
    let (a, mut b) = pipes();
    let t = thread::spawn(move || {
        read(&mut b).unwrap();
        write(&mut b, [0, 5, 77, 111, 1, 1, 0, 1]).unwrap();
        read(&mut b).unwrap();
        write(&mut b, [0; 8]).unwrap();
        assert!(read(&mut b).is_err());
    });
    let mut l = Statusleitung(Leitung::open(READ_ONLY, || Ok(a)).unwrap());
    assert!(l.status_v1(7, None).is_err());
    assert!(l.status_v1(7, None).is_err());
    drop(l);
    t.join().unwrap();
}

#[test]
fn missing_marker_blocks_replay() {
    let d = Dir::new();
    assert_eq!(op(&mut d.book(), 111, SEAL)[0], 0);
    let mark = d.0.join("tentakel-v1.stand");
    fs::remove_file(&mark).unwrap();
    assert!(ledger::Ledger::open(&d.0).is_err());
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
        assert!(ledger::Ledger::open(&d.0).is_err());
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
    assert!(ledger::Ledger::open(&d.0).is_err());
}
#[test]
fn invalid_grants_quarantine_wire() {
    for (req, reply) in [
        (BEGIN, [0; 8]),
        (BEGIN, [0, 1, 6000, 3, 0, 42, 7000, 0]),
        (BEGIN, [0, 1, 6000, 0, 0, 0, 7000, 0]),
        (STEP, [0, 99, 1, 0, 0, 0, 0, 0]),
        (STEP, [0, 1001, 1, 0, 0, 0, 0, 0]),
        (START, [0, 1, 0, 0, 0, 0, 0, 0]),
        (END, [6; 8]),
    ] {
        let (a, mut b) = pipes();
        let t = thread::spawn(move || {
            assert_eq!(read(&mut b).unwrap(), HELLO);
            write(&mut b, [0, 5, 77, 111, 1, 1, 0, 0]).unwrap();
            assert_eq!(read(&mut b).unwrap(), req);
            write(&mut b, reply).unwrap();
            assert!(read(&mut b).is_err());
        });
        let mut l = Leitung::open(HELLO, || Ok(a)).unwrap();
        assert!(l.aufruf(req).is_err());
        assert!(l.tx.is_none());
        t.join().unwrap();
    }
}
#[test]
fn inconsistent_status_never_ready() {
    for r in [
        [0, 1, 1, 5000, 4, 0, 1, 1],
        [0, 1, 1, 5000, 5, 0, 0, 0],
        [0, 1, 1, 5000, 1, 1, 0, 1],
        [0, 4, 6, 5000, 6, 1, 2, 0],
        [0, 3, 7, 5000, 2, 0, 0, 0],
    ] {
        assert!(Status::decode(7, Some(9), r).is_err());
    }
}
