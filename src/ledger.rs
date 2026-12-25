use super::*;
use std::collections::HashMap;
mod platz;
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Promised,
    Occupied,
    Warm,
    Orphan,
}
struct Lease {
    bus: u64,
    size: u64,
    baseline: u64,
    external: bool,
    allocated: bool,
    state: State,
    until: u64,
    count: u64,
    model: u64,
}
pub(super) struct Ledger {
    dir: PathBuf,
    journal: File,
    verified: std::collections::HashSet<u64>,
    start: std::time::Instant,
    pub(super) plan: Plan,
    times: learn::Times,
    ram: HashMap<u64, (u64, u64)>,
    budget: budget::Budget,
    items: HashMap<u64, Lease>,
    plaetze: HashMap<u64, platz::Platz>,
    platzbuch: File,
    diagnose: diagnose::Diagnose,
    baeume: HashMap<u64, std::sync::Arc<baum::Baum>>,
}
fn guard(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("client-{id}"))
}
pub(super) fn acquire(dir: &Path, id: u64) -> io::Result<File> {
    let f = File::options()
        .create_new(true)
        .write(true)
        .open(guard(dir, id))?;
    f.try_lock().map_err(io::Error::other)?;
    Ok(f)
}
/// Hält ein lebender Client seine Sperrdatei? Fehlt sie, hält sie niemand.
/// `None`, wenn das Betriebssystem keine klare Antwort gibt. Kein Fehler
/// eines einzelnen Clients darf den Dienst anhalten.
fn locked(dir: &Path, id: u64) -> Option<bool> {
    let f = match File::options().write(true).open(guard(dir, id)) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    match f.try_lock() {
        Ok(()) => Some(false),
        Err(fs::TryLockError::WouldBlock) => Some(true),
        Err(fs::TryLockError::Error(_)) => None,
    }
}
// Nur vollständige Datensätze wurden quittiert. Speicherbedarf unabhängig
// von der Dateilänge, auch bei vielen kleinen Aufträgen.
fn buch_lesen(path: &Path, mut lesen: impl FnMut(Frame) -> io::Result<()>) -> io::Result<()> {
    let mut f = File::open(path)?;
    let mut bytes = vec![0u8; 65536];
    let mut rest = 0;
    loop {
        let n = f.read(&mut bytes[rest..])?;
        if n == 0 {
            return Ok(());
        }
        let total = rest + n;
        for row in bytes[..total].as_chunks::<64>().0 {
            lesen(std::array::from_fn(|i| {
                u64::from_le_bytes(row[i * 8..i * 8 + 8].try_into().unwrap())
            }))?;
        }
        rest = total % 64;
        if rest > 0 {
            bytes.copy_within(total - rest..total, 0);
        }
    }
}
impl Ledger {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let mut items = HashMap::new();
        for f in fs::read_dir(dir)? {
            let f = f?;
            let name = f.file_name();
            if let Some(key) = name.to_string_lossy().strip_prefix("zusage-") {
                let id = key.parse().map_err(io::Error::other)?;
                let text = fs::read_to_string(f.path())?;
                let fields = text
                    .split_whitespace()
                    .map(str::parse::<u64>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(io::Error::other)?;
                let [bus, size, baseline, model, ref extra @ ..] = fields[..] else {
                    return Err(io::Error::other("Zusage beschädigt"));
                };
                items.insert(
                    id,
                    Lease {
                        bus,
                        size,
                        baseline,
                        model,
                        external: extra.first() != Some(&0),
                        allocated: extra.get(1) == Some(&1),
                        state: State::Orphan,
                        until: 0,
                        count: 1,
                    },
                );
            }
        }
        let path = dir.join("speicherbuch");
        if path.try_exists()? {
            buch_lesen(
                &path,
                |[id, bus, size, baseline, model, external, allocated, tag]| {
                    if tag != 0x47505503 || allocated > 1 || external > 1 {
                        return Err(io::Error::other("Speicherbuch beschädigt"));
                    }
                    if size == 0 {
                        items.remove(&id);
                    } else {
                        items.insert(
                            id,
                            Lease {
                                bus,
                                size,
                                baseline,
                                model,
                                external: external == 1,
                                allocated: allocated == 1,
                                state: State::Orphan,
                                until: 0,
                                count: 1,
                            },
                        );
                    }
                    Ok(())
                },
            )?;
        }
        // Beim Start auf offene Zusagen verkürzen. Alte Dateien erst nach
        // vollständiger Übernahme entfernen. Ein zweiter Start ist idempotent.
        let tmp = dir.join("speicherbuch.neu");
        let mut compact = File::create(&tmp)?;
        for (&id, l) in &items {
            Self::save(&mut compact, id, l)?
        }
        compact.sync_data()?;
        drop(compact);
        fs::rename(tmp, &path)?;
        for f in fs::read_dir(dir)? {
            let f = f?;
            if f.file_name()
                .to_string_lossy()
                .strip_prefix("zusage-")
                .is_some_and(|s| s.parse::<u64>().is_ok())
            {
                fs::remove_file(f.path())?
            }
        }
        let journal = File::options().append(true).open(path)?;
        let plaetze = platz::laden(dir)?;
        let platzbuch = platz::journal(dir, &plaetze)?;
        Ok(Self {
            dir: dir.into(),
            journal,
            verified: Default::default(),
            start: std::time::Instant::now(),
            items,
            plan: Plan::default(),
            times: Default::default(),
            ram: Default::default(),
            budget: budget::Budget::open(dir)?,
            plaetze,
            platzbuch,
            diagnose: Default::default(),
            baeume: Default::default(),
        })
        .and_then(Self::platz_nachholen)
    }
    pub fn tick(&self) -> u64 {
        self.budget
            .origin
            .saturating_add(self.start.elapsed().as_millis() as u64)
    }
    fn append(file: &mut File, frame: Frame) -> io::Result<()> {
        let mut bytes = [0; 64];
        for (word, n) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(frame) {
            *word = n.to_le_bytes()
        }
        file.write_all(&bytes)
    }
    fn save(file: &mut File, id: u64, l: &Lease) -> io::Result<()> {
        Self::append(
            file,
            [
                id,
                l.bus,
                l.size,
                l.baseline,
                l.model,
                l.external as u64,
                l.allocated as u64,
                0x47505503,
            ],
        )
    }
    fn remove(&mut self, id: u64) -> io::Result<()> {
        Self::append(&mut self.journal, [id, 0, 0, 0, 0, 0, 0, 0x47505503])?;
        self.items.remove(&id);
        Ok(())
    }
    pub fn pending(&self, bus: u64) -> u64 {
        self.items
            .values()
            .filter(|l| l.bus == bus && !l.allocated)
            .fold(self.platz_mib(bus), |s, l| s.saturating_add(l.size))
    }
    pub fn reap(&mut self) -> io::Result<()> {
        self.platz_abgleichen(self.tick())?;
        let mut done = Vec::new();
        for (&id, l) in &self.items {
            // Im Zweifel bleibt die Zusage gesperrt.
            if l.state == State::Orphan && !l.external && locked(&self.dir, id) == Some(false) {
                done.push(id)
            }
        }
        for id in done {
            let model = self.items[&id].model;
            self.budget.stop(model, self.tick())?;
            self.remove(id)?;
            let _ = fs::remove_file(guard(&self.dir, id));
        }
        Ok(())
    }
    pub fn dispatch(&mut self, id: u64, f: Frame, cards: &[Card], stamp: u64) -> io::Result<Frame> {
        let mut r = self.handle(id, f, cards, if f[0] == 1 { stamp } else { self.tick() })?;
        if matches!(f[0], 2..=4 | 7) && r[0] == 0 {
            r[4] = now().saturating_add(r[4].saturating_sub(self.tick()))
        }
        Ok(r)
    }
    fn frei(&self, c: &Card, id: u64, t: u64) -> bool {
        c.temp.is_some_and(|v| v < 70)
            && !self.plan.waiting_on(c.bus, t, id)
            && !self
                .items
                .iter()
                .any(|(&other, l)| other != id && l.bus == c.bus)
            && !self
                .plaetze
                .iter()
                .any(|(&other, p)| other != id && p.bus() == c.bus)
    }
    pub fn handle(&mut self, id: u64, f: Frame, cards: &[Card], stamp: u64) -> io::Result<Frame> {
        let [op, bus, size, model, headroom, _, _, _] = f;
        let denied = [1; 8];
        if matches!(op, 10..=14) || (op == 0 && self.plaetze.contains_key(&id)) {
            let mut r = self.platz(id, f, cards, stamp)?;
            if matches!(op, 10..=13) {
                self.diagnose.buchen(op, r[0]);
                // Interne Details ausschließlich lokal über die Bilanz ausgeben.
                if r[0] > 4 {
                    r[0] = 1;
                }
            }
            return Ok(r);
        }
        if op == 16 {
            return Ok(self.diagnose.stand());
        }
        if op == 15 {
            return Ok(if bus != 0 && cards.iter().any(|c| c.bus == bus) {
                self.plan.bilanz(bus)
            } else {
                denied
            });
        }
        if op == 8 {
            if size == 0 {
                self.ram.remove(&id);
            } else if model != 0 {
                self.ram.insert(id, (model, size));
            } else {
                return Ok(denied);
            }
            return Ok([0, model, size, 0, 0, 0, 0, 0]);
        }
        if op == 9 {
            return Ok([
                0,
                self.ram
                    .values()
                    .filter(|v| v.0 == model)
                    .map(|v| v.1)
                    .max()
                    .unwrap_or_default(),
                0,
                0,
                0,
                0,
                0,
                0,
            ]);
        }
        if op == 6 || op == 0 {
            self.plan.cancel(id);
            if op == 6 {
                return Ok([0; 8]);
            }
            self.ram.remove(&id);
            self.verified.remove(&id);
            if let Some(l) = self.items.get_mut(&id) {
                l.state = State::Orphan
            }
            return Ok([0; 8]);
        }
        if op == 1 {
            return Ok([0, stamp, cards.len() as u64, 0, 0, 0, 0, 0]);
        }
        if op == 2 {
            if f[7] & !(1 << 63) > 65535
                || size == 0
                || model == 0
                || f[6] > 1
                || size > headroom
                || self.items.contains_key(&id)
                || (!self.verified.contains(&id) && locked(&self.dir, id) != Some(true))
            {
                return Ok(denied);
            }
            self.verified.insert(id);
            let bonus = !self.budget.fits(model, stamp, f[5]);
            if self.rechnet(model)
                || self.items.values().any(|l| l.model == model)
                || (bonus
                    && (!self.budget.allowed(model, stamp, f[5], true)
                        || !cards
                            .iter()
                            .any(|c| (bus == 0 || c.bus == bus) && self.frei(c, id, stamp))))
            {
                self.plan.cancel(id);
                return Ok([3, 0, 0, 0, 0, 0, 0, 0]);
            }
            let count = (f[7] & 65535).max(1);
            let comparable = cards.len() > 1
                && cards
                    .iter()
                    .all(|c| self.times.estimate(model, c.bus, count).is_some());
            self.plan.submit(id, f, stamp);
            let Some(c) = cards
                .iter()
                .filter(|c| c.bus != 0 && (bus == 0 || c.bus == bus))
                .filter(|c| {
                    if (f[6] == 0 && self.plan.pressure(c.bus, stamp))
                        || c.temp.is_some_and(|v| v >= 70)
                        || (bonus && !self.frei(c, id, stamp))
                    {
                        return false;
                    }
                    let available = c
                        .free
                        .saturating_sub(self.pending(c.bus))
                        .saturating_sub(if c.display { 1024 } else { 256 });
                    let loaded: Vec<_> = self
                        .items
                        .values()
                        .filter(|l| {
                            l.bus == c.bus && matches!(l.state, State::Warm | State::Occupied)
                        })
                        .map(|l| l.model)
                        .collect();
                    self.plan.first(c.bus, available, &loaded) == Some(id)
                })
                .min_by_key(|c| {
                    let warm = self.items.values().any(|l| {
                        l.bus == c.bus
                            && l.model == model
                            && matches!(l.state, State::Warm | State::Occupied)
                    });
                    (
                        !warm,
                        c.display && f[6] == 0,
                        if comparable {
                            self.times
                                .estimate(model, c.bus, count)
                                .unwrap_or_default()
                                .saturating_mul(100 + c.load.min(100))
                        } else {
                            c.load
                        },
                        c.load,
                        std::cmp::Reverse(c.free),
                    )
                })
            else {
                return Ok([2, 0, 0, 0, 0, 0, 0, 0]);
            };
            let bus = c.bus;
            let start = std::time::Instant::now();
            let until = self.budget.book(model, stamp, f[5], bonus)?;
            let journal = start.elapsed();
            self.plan.grant(id, bus, model);
            if bonus {
                self.plan.zusatz(bus, f[5]);
            }
            self.plan.defer_model(model);
            self.items.insert(
                id,
                Lease {
                    bus,
                    size,
                    baseline: c.free,
                    external: f[7] >> 63 == 1,
                    allocated: false,
                    state: State::Promised,
                    until,
                    count,
                    model,
                },
            );
            let write = std::time::Instant::now();
            Self::save(&mut self.journal, id, &self.items[&id])?;
            let cost = journal + write.elapsed();
            return Ok([
                0,
                bus,
                size,
                model,
                until,
                count,
                self.times.estimate(model, bus, count).unwrap_or(0),
                cost.as_nanos() as u64,
            ]);
        }
        let mut extra = false;
        if op == 7 {
            if let Some(l) = self.items.get(&id).filter(|l| l.state == State::Warm) {
                let Some(c) = cards.iter().find(|c| c.bus == l.bus) else {
                    return Ok([3; 8]);
                };
                extra = !self.budget.fits(l.model, stamp, f[5]);
                if c.temp.is_some_and(|t| t >= 70)
                    || self.plan.pressure(l.bus, stamp)
                    || (extra
                        && (!self.frei(c, id, stamp)
                            || !self.budget.allowed(l.model, stamp, f[5], true)))
                {
                    return Ok([3; 8]);
                }
            }
        }
        let Some(l) = self.items.get_mut(&id) else {
            return Ok(denied);
        };
        let mut info = [0, l.bus, l.size, l.model, l.until, 0, 0, 0];
        match op {
            3 if l.state == State::Promised
                && stamp < l.until
                && cards.iter().any(|c| {
                    c.bus == l.bus && c.total > 0 && c.free <= l.baseline.saturating_sub(l.size)
                }) =>
            {
                l.allocated = true;
                Self::save(&mut self.journal, id, l)?;
                l.state = State::Occupied
            }
            4 if l.state == State::Occupied => {
                self.budget.pause(l.model, stamp)?;
                l.state = State::Warm
            }
            7 if l.state == State::Warm => {
                if self.plaetze.values().any(|p| p.rechnet(l.model))
                    || self.plan.must_yield(l.bus, l.model, stamp)
                {
                    return Ok([3; 8]);
                }
                l.until = self.budget.book(l.model, stamp, f[5], extra)?;
                self.plan.grant(id, l.bus, l.model);
                if extra {
                    self.plan.zusatz(l.bus, f[5]);
                }
                self.plan.defer_model(l.model);
                info[4] = l.until;
                l.state = State::Occupied;
            }
            5 => {
                if l.state == State::Warm {
                    self.budget.flush_pause()?
                } else {
                    self.budget.stop(l.model, stamp)?
                }
                self.times.record(l.model, l.bus, l.count, f[5]);
                self.remove(id)?
            }
            _ => return Ok(denied),
        }
        Ok(info)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absturz_und_neustart() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("buch-{}-{}", std::process::id(), now()));
        fs::create_dir(&dir)?;
        let a = acquire(&dir, 1)?;
        let b = acquire(&dir, 2)?;
        let mut book = Ledger::open(&dir)?;
        let mut cards = [Card {
            bus: 1,
            free: 7000,
            total: 8192,
            ..Default::default()
        }];
        let f = [2, 1, 4000, 42, 5000, 100, 0, 0];
        assert_eq!(book.handle(1, f, &cards, 1)?[0], 0);
        assert_ne!(book.handle(2, f, &cards, 1)?[0], 0);
        cards[0].free = 3000;
        for op in [3, 4] {
            let mut q = [0; 8];
            q[0] = op;
            assert_eq!(book.handle(1, q, &cards, 1)?[0], 0)
        }
        assert_eq!(book.pending(1), 0);
        drop(book);
        let mut book = Ledger::open(&dir)?;
        book.reap()?;
        assert_eq!(book.pending(1), 0);
        assert_eq!(book.items.len(), 1);
        // Ein parallel gestarteter Unix-Prozess kann die Sperre bis exec erben.
        #[cfg(unix)]
        a.unlock()?;
        drop(a);
        book.reap()?;
        assert!(book.items.is_empty());
        book.reap()?;
        assert_eq!(book.pending(1), 0);
        drop(b);
        fs::remove_dir_all(dir)
    }
}
#[test]
fn messwerte_lenken_auswahl() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("karten-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let guard = acquire(&dir, 1)?;
    let mut book = Ledger::open(&dir)?;
    let c = Card {
        bus: 1,
        free: 7000,
        total: 8192,
        display: true,
        load: 5,
        ..Default::default()
    };
    let cards = [
        c,
        Card {
            bus: 2,
            free: 24000,
            total: 24576,
            display: false,
            ..c
        },
    ];
    let mut job = [2, 0, 500, 11, 1000, 10, 0, 1];
    assert_eq!(book.handle(1, job, &cards, 0)?[1], 2);
    let release = [5, 0, 0, 0, 0, 0, 0, 0];
    book.handle(1, release, &cards, 1)?;
    for t in 1..=6 {
        job[1] = 1 + t % 2;
        job[6] = 1;
        assert_eq!(book.handle(1, job, &cards, t * 10)?[0], 0);
        let mut finish = release;
        finish[5] = job[1] * 1000;
        book.handle(1, finish, &cards, t * 10 + 1)?;
    }
    job[1] = 0;
    let r = book.handle(1, job, &cards, 70)?;
    assert_eq!((r[1], r[6]), (1, 1000));
    drop(guard);
    drop(book);
    fs::remove_dir_all(dir)
}
#[test]
fn ueberziehen_und_externer_prozess() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("extern-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let a = acquire(&dir, 1)?;
    let b = acquire(&dir, 2)?;
    let cards = [Card {
        bus: 1,
        free: 16000,
        total: 20000,
        ..Default::default()
    }];
    let mut book = Ledger::open(&dir)?;
    let mut f = [2, 1, 1000, 7, 16000, 100000, 0, 0];
    assert_eq!(book.handle(1, f, &cards, 0)?[0], 0);
    f[5] = 80000;
    assert_eq!(book.handle(2, f, &cards, 101000)?[0], 3);
    book.handle(1, [5, 0, 0, 0, 0, 0, 0, 0], &cards, 102000)?;
    assert_eq!(book.handle(2, f, &cards, 102001)?[0], 3);
    f[2] = 10000;
    f[3] = 8;
    f[7] = 1 << 63;
    assert_eq!(book.handle(1, f, &cards, 102010)?[0], 0);
    drop(a);
    drop(book);
    let mut book = Ledger::open(&dir)?;
    book.reap()?;
    assert_eq!(book.pending(1), 10000);
    f[7] = 0;
    f[3] = 9;
    assert_eq!(book.handle(2, f, &cards, 103000)?[0], 2);
    drop(b);
    drop(book);
    fs::remove_dir_all(dir)
}
#[test]
fn journal_neustart_ohne_wiederbelebung() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("wal-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let guard = acquire(&dir, 9)?;
    let mut book = Ledger::open(&dir)?;
    let cards = [Card {
        bus: 1,
        free: 16000,
        total: 20000,
        ..Default::default()
    }];
    for m in 1..=64 {
        assert_eq!(
            book.handle(9, [2, 1, 1000, m, 1000, 100, 0, 0], &cards, 1)?[0],
            0
        );
        book.handle(9, [5, 0, 0, 0, 0, 0, 0, 0], &cards, 1)?;
    }
    assert_eq!(
        book.handle(9, [2, 1, 2500, 100, 3000, 100, 0, 0], &cards, 1)?[0],
        0
    );
    book.journal.write_all(&[0; 32])?;
    drop(book);
    let book = Ledger::open(&dir)?;
    assert_eq!(book.items.len(), 1);
    assert_eq!(book.pending(1), 2500);
    assert_eq!(book.journal.metadata()?.len(), 64);
    drop(book);
    drop(guard);
    fs::remove_dir_all(dir)
}
/// Kein einzelner Rahmen eines Clients darf den Dienst anhalten. Nur Schreibfehler
/// der Bücher sind ein Grund dafür. Clients ohne Sperrdatei werden abgelehnt.
#[test]
fn fehlerhafte_rahmen_halten_den_dienst_nicht_an() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("rahmen-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    // Nur die Clients 1 und 2 haben eine Sperrdatei, 3 und 4 nicht.
    let guards = [acquire(&dir, 1)?, acquire(&dir, 2)?];
    let mut book = Ledger::open(&dir)?;
    let mut modell = std::process::Command::new(if cfg!(windows) { "findstr" } else { "cat" })
        .args(cfg!(windows).then_some("x"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()?;
    let cards = [
        Card {
            bus: 1,
            free: 7000,
            total: 8192,
            display: true,
            temp: Some(50),
            uuid: 3,
            ..Default::default()
        },
        Card {
            bus: 2,
            free: 24000,
            total: 24576,
            temp: None,
            ..Default::default()
        },
    ];
    let werte = [
        0,
        1,
        2,
        7,
        100,
        1000,
        20480,
        65535,
        65536,
        180_000,
        180_001,
        1 << 63,
        u64::MAX,
    ];
    let mut zufall = 0x2545_f491_4f6c_dd1du64;
    let mut wahl = |n: usize| {
        zufall ^= zufall << 13;
        zufall ^= zufall >> 7;
        zufall ^= zufall << 17;
        (zufall % n as u64) as usize
    };
    for t in 0..20_000u64 {
        // Clients 1 bis 4 sprechen Protokoll 3, 5 bis 8 Protokoll 4, wie in erlaubt().
        let id = 1 + wahl(8) as u64;
        let op = if id <= 4 {
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15][wahl(11)]
        } else {
            [0, 10, 11, 12, 13][wahl(5)]
        };
        let mut f = [op, 0, 0, 0, 0, 0, 0, 0];
        for w in &mut f[1..] {
            *w = werte[wahl(werte.len())];
        }
        if wahl(2) == 0 {
            f[1] = 1 + wahl(2) as u64;
        }
        if op == 2 && wahl(2) == 0 {
            // Häufiger gültige Zusagen, damit auch Belegen, Warmhalten und Fortsetzen laufen.
            f[2..8].copy_from_slice(&[
                100 + wahl(900) as u64,
                1 + wahl(3) as u64,
                u64::MAX,
                1 + wahl(500) as u64,
                0,
                0,
            ]);
        }
        if op == 11 {
            // Nur der eigene Modellprozess oder ungültige Kennungen, nie ein fremder Prozess.
            f[1] = [modell.id() as u64, 0, u64::MAX][wahl(3)];
        }
        book.handle(id, f, &cards, t * 50)
            .map_err(|e| io::Error::other(format!("Rahmen {f:?} von {id}: {e}")))?;
        if t % 97 == 0 {
            book.reap()?;
        }
    }
    modell.kill()?;
    modell.wait()?;
    book.reap()?;
    drop(book);
    drop(guards);
    fs::remove_dir_all(dir)
}
/// Fehlt die Sperrdatei einer verwaisten Zusage, startet der Dienst trotzdem.
#[test]
fn verwaiste_zusage_ohne_sperrdatei() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("ohne-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let g = acquire(&dir, 1)?;
    let mut book = Ledger::open(&dir)?;
    let cards = [Card {
        bus: 1,
        free: 7000,
        total: 8192,
        ..Default::default()
    }];
    assert_eq!(
        book.handle(1, [2, 1, 1000, 5, 2000, 100, 0, 0], &cards, 1)?[0],
        0
    );
    drop(book);
    drop(g);
    fs::remove_file(guard(&dir, 1))?;
    let mut book = Ledger::open(&dir)?;
    book.reap()?;
    assert_eq!(book.pending(1), 0);
    drop(book);
    fs::remove_dir_all(dir)
}

#[test]
fn diagnose_ohne_treiber_und_ohne_geaenderte_absage() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("diagnose-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let mut b = Ledger::open(&dir)?;
    let k = [Card {
        bus: 1,
        uuid: 3,
        total: 8192,
        free: 7000,
        ..Default::default()
    }];
    let lesen = [16, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(b.dispatch(2, lesen, &[], 1)?, [0; 8]);
    assert_eq!(b.dispatch(1, [10, 0, 1024, 0, 0, 0, 0, 0], &k, 1)?[0], 0);
    assert_eq!(
        b.dispatch(1, [12, 5, 30000, 30000, 0, 0, 0, 0], &k, 2)?,
        [1, 0, 0, 0, 0, 0, 0, 0]
    );
    for _ in 0..2 {
        assert_eq!(
            b.dispatch(2, lesen, &[], 3)?,
            [0, 1, 0, 0, 0, 1, 12, diagnose::INAKTIV]
        );
    }
    assert_eq!(b.pending(1), 1024);
    drop(b);
    fs::remove_dir_all(dir)
}

#[test]
fn blockgrenze_und_unvollstaendiger_schluss() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("block-{}-{}", std::process::id(), now()));
    let mut f = File::create(&path)?;
    for i in 0..2050 {
        Ledger::append(&mut f, [i; 8])?;
    }
    f.write_all(&[1; 63])?;
    drop(f);
    let mut n = 0;
    buch_lesen(&path, |r| {
        assert_eq!(r, [n; 8]);
        n += 1;
        Ok(())
    })?;
    assert_eq!(n, 2050);
    fs::remove_file(path)
}
