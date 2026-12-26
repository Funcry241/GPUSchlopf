//! Eine Zusage pro Client und Auftrag. Eine verlorene Antwort erlaubt keinen zweiten Start.
use super::*;
type Key = (u64, u64);
const INVALID: Frame = [1, 0, 0, 0, 0, 0, 0, 0];
const REPLAY: Frame = [5, 0, 0, 0, 0, 0, 0, 0];
const TAG: u64 = 0x54454e5400010000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
enum Phase {
    Rejected = 1,
    Waiting,
    Granted,
    Running,
    Between,
    Done,
    Result,
    Cancelled,
    Unknown,
    Busy,
}
use Phase::*;
impl Phase {
    fn active(self) -> bool {
        matches!(self, Waiting | Granted | Running | Between)
    }
}
#[derive(Clone, Copy)]
struct Entry {
    owner: u64,
    model: u64,
    phase: Phase,
    step: u64,
}
impl Entry {
    fn follows(self, previous: Option<Self>) -> bool {
        let Some(old) = previous else {
            return self.step == 0
                && match self.phase {
                    Rejected | Busy => self.owner == 0,
                    Waiting => self.owner != 0 && self.model != 0,
                    _ => false,
                };
        };
        if old.owner != self.owner || old.model != self.model {
            return false;
        }
        if self.phase == Granted {
            return matches!(old.phase, Waiting | Granted | Between)
                && old.step.checked_add(1) == Some(self.step);
        }
        self.step == old.step
            && matches!(
                (old.phase, self.phase),
                (Granted, Running)
                    | (Running, Between)
                    | (Waiting, Cancelled)
                    | (
                        Granted | Running | Between,
                        Unknown | Done | Result | Cancelled
                    )
                    | (Unknown, Done | Result | Cancelled)
            )
    }
}
pub(super) struct Orders {
    log: File,
    len: u64,
    stand: File,
    entries: HashMap<Key, Entry>,
    active: HashMap<u64, Key>,
}
fn check(words: &[u64]) -> u64 {
    words
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .fold(0xcbf29ce484222325, |v, b| {
            (v ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}
fn checks(rows: &[[u8; 64]]) -> [u64; 4] {
    let mut sums = [0xcbf29ce484222325u64; 4];
    if let [a, b, c, d] = rows {
        for i in 0..56 {
            for (s, x) in sums.iter_mut().zip([a[i], b[i], c[i], d[i]]) {
                *s = (*s ^ u64::from(x)).wrapping_mul(0x100000001b3);
            }
        }
    } else {
        for (s, row) in sums.iter_mut().zip(rows) {
            let words: [u64; 7] = std::array::from_fn(|i| {
                u64::from_le_bytes(row[i * 8..i * 8 + 8].try_into().unwrap())
            });
            *s = check(&words);
        }
    }
    sums
}
fn damaged() -> io::Error {
    io::Error::other("TENTAKEL-Auftragsbuch beschädigt oder inkompatibel")
}
impl Orders {
    pub(super) fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("tentakel-v1.log");
        let mark = dir.join("tentakel-v1.stand");
        let exists = path.try_exists()?;
        if exists != mark.try_exists()? {
            return Err(damaged());
        }
        let mut log = File::options()
            .create_new(!exists)
            .read(true)
            .append(true)
            .open(path)?;
        let mut stand = File::options()
            .create_new(!exists)
            .read(true)
            .write(true)
            .open(mark)?;
        let len = log.metadata()?.len();
        let known = if exists {
            if stand.metadata()?.len() != 8 {
                return Err(damaged());
            }
            let mut raw = [0; 8];
            stand.read_exact(&mut raw)?;
            u64::from_le_bytes(raw)
        } else {
            0
        };
        if known > len || !known.is_multiple_of(64) || !len.is_multiple_of(64) {
            return Err(damaged());
        }
        use std::io::Seek;
        log.rewind()?;
        let mut s = Self {
            log,
            len,
            stand,
            entries: HashMap::new(),
            active: HashMap::new(),
        };
        let input = &mut s.log;
        let mut buffer = vec![0u8; len.min(65536) as usize];
        let mut rest = len;
        let mut pending: Option<(Key, &mut Entry)> = None;
        while rest != 0 {
            let n = rest.min(buffer.len() as u64) as usize;
            input.read_exact(&mut buffer[..n])?;
            rest -= n as u64;
            for rows in buffer[..n].as_chunks::<64>().0.chunks(4) {
                // Vier unabhängige Prüfsummen parallel rechnen. Der Rest nutzt dieselbe Einzelprüfung wie der Schreiber.
                let sums = checks(rows);
                for (row, sum_expected) in rows.iter().zip(sums) {
                    let f: Frame = std::array::from_fn(|i| {
                        u64::from_le_bytes(row[i * 8..i * 8 + 8].try_into().unwrap())
                    });
                    let [tag, c, j, owner, model, p, step, sum] = f;
                    if tag != TAG || c == 0 || j == 0 || sum != sum_expected {
                        return Err(damaged());
                    }
                    let phase = match p {
                        1 => Rejected,
                        2 => Waiting,
                        3 => Granted,
                        4 => Running,
                        5 => Between,
                        6 => Done,
                        7 => Result,
                        8 => Cancelled,
                        9 => Unknown,
                        10 => Busy,
                        _ => return Err(damaged()),
                    };
                    let key = (c, j);
                    let entry = Entry {
                        owner,
                        model,
                        phase,
                        step,
                    };
                    // Bei benachbarten Schritten bleibt der Eintrag direkt erreichbar.
                    if let Some((last, slot)) = pending.as_mut() {
                        if *last == key {
                            if !entry.follows(Some(**slot)) {
                                return Err(damaged());
                            }
                            **slot = entry;
                            continue;
                        }
                    }
                    use std::collections::hash_map::Entry as Slot;
                    let slot = match s.entries.entry(key) {
                        Slot::Vacant(slot) if entry.follows(None) => slot.insert(entry),
                        Slot::Occupied(mut slot) if entry.follows(Some(*slot.get())) => {
                            slot.insert(entry);
                            slot.into_mut()
                        }
                        _ => return Err(damaged()),
                    };
                    pending = Some((key, slot));
                }
            }
        }
        if input.metadata()?.len() != len {
            return Err(damaged());
        }
        // Erst nach vollständiger Prüfung einen unbestätigten Überhang sichern.
        if !exists || known < len {
            s.log.sync_all()?;
            s.confirm(len)?;
        }
        // Nach Dienstabbruch keine lebende Leitung unterstellen.
        let lost: Vec<_> = s
            .entries
            .iter()
            .filter(|(_, e)| e.phase.active())
            .map(|(&k, &e)| (k, e))
            .collect();
        for (k, e) in lost {
            s.lost(k, e)?;
        }
        Ok(s)
    }
    fn confirm(&mut self, len: u64) -> io::Result<()> {
        use std::io::Seek;
        self.stand.rewind()?;
        self.stand.write_all(&len.to_le_bytes())?;
        self.stand.sync_all()?;
        self.len = len;
        Ok(())
    }
    fn put(&mut self, k: Key, e: Entry) -> io::Result<()> {
        let mut row = [TAG, k.0, k.1, e.owner, e.model, e.phase as u64, e.step, 0];
        row[7] = check(&row[..7]);
        Ledger::append(&mut self.log, row)?;
        self.log.sync_all()?;
        let next = self.len.checked_add(64).ok_or_else(damaged)?;
        if self.log.metadata()?.len() != next {
            return Err(damaged());
        }
        self.confirm(next)?;
        self.entries.insert(k, e);
        if e.phase.active() {
            self.active.insert(e.owner, k);
        } else if self.active.get(&e.owner) == Some(&k) {
            self.active.remove(&e.owner);
        }
        Ok(())
    }
    fn lost(&mut self, k: Key, e: Entry) -> io::Result<()> {
        // Ohne erteiltes erstes Fenster durfte keinerlei Rechnung beginnen.
        self.put(
            k,
            Entry {
                phase: if e.phase == Waiting {
                    Cancelled
                } else {
                    Unknown
                },
                ..e
            },
        )
    }
    pub(super) fn disconnect(&mut self, id: u64) -> io::Result<()> {
        if let Some(&k) = self.active.get(&id) {
            self.lost(k, self.entries[&k])?;
        }
        Ok(())
    }
}
// Alle Messwerte müssen zur gleichen eindeutig identifizierten Karte gehören.
// Unbekannte Temperatur, fehlender Speicherwert und mehrdeutige Zuordnung sperren.
fn usable(c: &Card, cards: &[Card]) -> bool {
    c.bus != 0
        && c.uuid != 0
        && c.total > 0
        && c.free <= c.total
        && c.temp.is_some()
        && cards.iter().filter(|x| x.bus == c.bus).count() == 1
        && cards.iter().filter(|x| x.uuid == c.uuid).count() == 1
}
impl Ledger {
    fn bound_card_ready(&self, id: u64, cards: &[Card]) -> bool {
        self.plaetze.get(&id).is_some_and(|p| {
            cards.iter().any(|c| {
                c.bus == p.bus()
                    && c.uuid == p.uuid
                    && usable(c, cards)
                    && c.temp.is_some_and(|t| t < 70)
            })
        })
    }
    fn status(&self, k: Key, cards: &[Card]) -> Frame {
        let mut health = if !cards.iter().any(|c| usable(c, cards)) {
            4
        } else if cards.iter().any(|c| {
            usable(c, cards)
                && c.temp.is_some_and(|t| t < 70)
                && c.free.saturating_sub(self.pending(c.bus)) > if c.display { 1024 } else { 256 }
        }) {
            1
        } else {
            3
        };
        let mut reason = match health {
            1 => 1,
            3 => 2,
            _ => 3,
        };
        let mut phase = 0;
        let mut free = 2;
        let mut result = 2;
        let mut step = 0;
        if k.1 != 0 {
            if let Some(e) = self.orders.entries.get(&k) {
                if e.phase.active() && !self.bound_card_ready(e.owner, cards) {
                    health = 4;
                    reason = 3;
                }
                step = e.step;
                free = u64::from(e.owner == 0 || !self.plaetze.contains_key(&e.owner));
                result = match e.phase {
                    Result => 1,
                    Unknown => 2,
                    _ => 0,
                };
                phase = match e.phase {
                    Rejected => 1,
                    Busy => {
                        if health != 4 {
                            health = 3;
                            reason = 2;
                        }
                        1
                    }
                    Waiting | Granted | Between => {
                        if health != 4 {
                            health = 3;
                            reason = 4;
                        }
                        2
                    }
                    Running if self.baeume.get(&e.owner).is_some_and(|b| !b.leer()) => {
                        if health != 4 {
                            health = 2;
                            reason = 5;
                        }
                        3
                    }
                    Running | Unknown => {
                        health = 4;
                        reason = 6;
                        result = 2;
                        6
                    }
                    Done | Result => 4,
                    Cancelled => 5,
                };
                if matches!(phase, 4 | 5) && free == 0 && health != 4 {
                    health = 3;
                    reason = 7;
                }
            } else {
                health = 4;
                reason = 6;
                phase = 6;
            }
        }
        [0, health, reason, 5000, phase, free, result, step]
    }
    pub(super) fn tentakel(
        &mut self,
        id: u64,
        f: Frame,
        cards: &[Card],
        stamp: u64,
    ) -> io::Result<Frame> {
        let [op, c, j, a, b, d, x, y] = f;
        let k = (c, j);
        let used = match op {
            20 | 27 => 3,
            22 | 24 | 25 => 4,
            26 => 5,
            23 => 6,
            _ => 8,
        };
        if f[used..].iter().any(|&v| v != 0) || c == 0 || (op != 20 && j == 0) {
            return Ok(INVALID);
        }
        if op == 20 {
            return Ok(self.status(k, cards));
        }
        let old = self.orders.entries.get(&k).copied();
        if op == 21 || op == 27 {
            if old.is_some() {
                return Ok(REPLAY);
            }
            if self.orders.active.contains_key(&id) || self.plaetze.contains_key(&id) {
                return Ok(INVALID);
            }
            let mut e = Entry {
                owner: 0,
                model: a,
                phase: Rejected,
                step: 0,
            };
            if op == 27 {
                self.orders.put(k, e)?;
                return Ok([0; 8]);
            }
            if a == 0 || b == 0 || y > 300000 {
                return Ok(INVALID);
            }
            let eligible: Vec<_> = cards.iter().copied().filter(|c| usable(c, cards)).collect();
            let reply = if eligible.is_empty() {
                [4, 0, 0, 0, 0, 0, 0, 0]
            } else {
                self.platz(id, [10, 0, b, d, x, a, c, y], &eligible, stamp)?
            };
            match reply[0] {
                0 => {
                    e.owner = id;
                    e.phase = Waiting
                }
                2 | 4 => e.phase = Busy,
                _ => {}
            }
            self.orders.put(k, e)?;
            return Ok(reply);
        }
        let Some(mut e) = old else { return Ok(INVALID) };
        let same = e.owner == id && self.orders.active.get(&id) == Some(&k);
        if op == 26 {
            // Später Abschluss braucht die ursprüngliche Sitzungskennung als Beleg.
            let outcome = match a {
                0 => Cancelled,
                1 => Done,
                2 => Result,
                _ => return Ok(INVALID),
            };
            if b == 0 || e.owner != b {
                return Ok(INVALID);
            }
            if e.phase == outcome {
                return Ok([0; 8]);
            }
            if !(same || e.phase == Unknown) || (e.step == 0 && outcome != Cancelled) {
                return Ok(INVALID);
            }
            if same
                && matches!(e.phase, Running | Granted)
                && self.plaetze.get(&id).is_some_and(|p| p.rechnet(e.model))
            {
                self.platz(id, [13, 0, 0, 0, 0, 0, 0, 0], cards, stamp)?;
            }
            e.phase = outcome;
            self.orders.put(k, e)?;
            if same && self.plaetze.contains_key(&id) {
                self.platz(id, [0; 8], cards, stamp)?;
            }
            return Ok([0; 8]);
        }
        if !same {
            return Ok(REPLAY);
        }
        // Rückgabe und Abschluss funktionieren auch nach Verlust der Karte.
        if (22..=24).contains(&op) && !self.bound_card_ready(id, cards) {
            return Ok([4, 0, 0, 0, 0, 0, 0, 0]);
        }
        let mut reply = [0; 8];
        match op {
            22 if matches!(e.phase, Waiting | Between) => {
                reply = self.platz(id, [11, a, 0, 0, 0, 0, 0, 0], cards, stamp)?;
                if reply[0] == 0 {
                    self.platzbuch.sync_all()?;
                }
                return Ok(reply);
            }
            23 if matches!(e.phase, Waiting | Between) && e.step.checked_add(1) == Some(a) => {
                reply = self.platz(id, [12, e.model, b, d, 0, 0, 0, 0], cards, stamp)?;
                if reply[0] != 0 {
                    return Ok(reply);
                }
                self.platzbuch.sync_all()?;
                e.step = a;
                e.phase = Granted;
            }
            24 if e.phase == Granted
                && a == e.step
                && self.baeume.get(&id).is_some_and(|p| !p.leer()) =>
            {
                e.phase = Running;
            }
            25 if e.phase == Running && a == e.step => {
                reply = self.platz(id, [13, 0, 0, 0, 0, 0, 0, 0], cards, stamp)?;
                if reply[0] != 0 {
                    return Ok(reply);
                }
                e.phase = Between;
            }
            _ => return Ok(INVALID),
        }
        // 23 sichert Kennung und Schrittnummer vor der Zusage. Bei einem
        // Neustart werden Granted, Running und Between alle zu Unknown.
        // 24/25 verändern nur den Stand dieser Leitung. Abschluss und
        // Verbindungsverlust bleiben eigenständige dauerhafte Einträge.
        match e.phase {
            Granted => self.orders.put(k, e)?,
            Running | Between => {
                self.orders.entries.insert(k, e);
            }
            _ => return Err(damaged()),
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_compact_steps() {
        let mut prev = None;
        for (phase, step) in [
            (Waiting, 0),
            (Granted, 1),
            (Running, 1),
            (Between, 1),
            (Granted, 2),
            (Granted, 3),
            (Unknown, 3),
            (Result, 3),
        ] {
            let entry = Entry {
                phase,
                step,
                owner: 7,
                model: 5,
            };
            assert!(entry.follows(prev));
            assert!(!Entry {
                step: step + 1,
                ..entry
            }
            .follows(prev));
            if prev.is_some() {
                assert!(!Entry { owner: 8, ..entry }.follows(prev));
            }
            prev = Some(entry);
        }
        assert!(!prev.unwrap().follows(prev));
    }
    #[test]
    fn checksum_all_lanes() {
        for n in 1..=4 {
            let mut rows = [[0u8; 64]; 4];
            for i in 0..n * 64 {
                rows[i / 64][i % 64] = i as u8;
                let batch = checks(&rows[..n]);
                for j in 0..n {
                    assert_eq!(batch[j], checks(&rows[j..=j])[0]);
                }
            }
        }
    }
}
