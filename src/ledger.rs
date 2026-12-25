use super::*;
use std::collections::HashMap;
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
    start: std::time::Instant,
    plan: Plan,
    times: learn::Times,
    ram: HashMap<u64, (u64, u64)>,
    budget: budget::Budget,
    items: HashMap<u64, Lease>,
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
fn locked(dir: &Path, id: u64) -> io::Result<bool> {
    let f = File::options().write(true).open(guard(dir, id))?;
    match f.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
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
        Ok(Self {
            dir: dir.into(),
            start: std::time::Instant::now(),
            items,
            plan: Plan::default(),
            times: Default::default(),
            ram: Default::default(),
            budget: budget::Budget::open(dir)?,
        })
    }
    pub fn tick(&self) -> u64 {
        self.budget
            .origin
            .saturating_add(self.start.elapsed().as_millis() as u64)
    }
    fn save(dir: &Path, id: u64, l: &Lease) -> io::Result<()> {
        let path = dir.join(format!("tmp-{id}"));
        let mut f = File::create(&path)?;
        f.write_all(
            format!(
                "{} {} {} {} {} {}\n",
                l.bus, l.size, l.baseline, l.model, l.external as u8, l.allocated as u8
            )
            .as_bytes(),
        )?;
        f.sync_data()?;
        drop(f);
        fs::rename(path, dir.join(format!("zusage-{id}")))
    }
    fn path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("zusage-{id}"))
    }
    fn remove(&mut self, id: u64) -> io::Result<()> {
        fs::remove_file(self.path(id))?;
        self.items.remove(&id);
        Ok(())
    }
    pub fn pending(&self, bus: u64) -> u64 {
        self.items
            .values()
            .filter(|l| l.bus == bus && !l.allocated)
            .fold(0u64, |s, l| s.saturating_add(l.size))
    }
    pub fn reap(&mut self) -> io::Result<()> {
        let mut done = Vec::new();
        for (&id, l) in &self.items {
            if l.state == State::Orphan && !l.external && !locked(&self.dir, id)? {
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
    pub fn handle(&mut self, id: u64, f: Frame, cards: &[Card], stamp: u64) -> io::Result<Frame> {
        let [op, bus, size, model, headroom, _, _, _] = f;
        let denied = [1; 8];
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
                || !locked(&self.dir, id)?
            {
                return Ok(denied);
            }
            if self.items.values().any(|l| l.model == model)
                || !self.budget.fits(model, stamp, f[5])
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
            let until = self.budget.charge(model, stamp, f[5])?;
            let journal = start.elapsed();
            self.plan.grant(id, bus, model);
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
            Self::save(&self.dir, id, &self.items[&id])?;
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
                Self::save(&self.dir, id, l)?;
                l.state = State::Occupied
            }
            4 if l.state == State::Occupied => {
                self.budget.stop(l.model, stamp)?;
                l.state = State::Warm
            }
            7 if l.state == State::Warm => {
                if !self.budget.fits(l.model, stamp, f[5])
                    || self.plan.must_yield(l.bus, l.model, stamp)
                {
                    return Ok([3; 8]);
                }
                l.until = self.budget.charge(l.model, stamp, f[5])?;
                self.plan.grant(id, l.bus, l.model);
                self.plan.defer_model(l.model);
                info[4] = l.until;
                l.state = State::Occupied;
            }
            5 => {
                if l.state != State::Warm {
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
