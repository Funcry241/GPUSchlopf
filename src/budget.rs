use super::*;
use std::collections::HashMap;
const WINDOW: u64 = 600_000;
pub const LIMIT: u64 = 180_000;
pub const EXTRA: u64 = 20_000;
// Kumulierte Dauer vor dem jeweiligen Intervall. Der erste angeschnittene
// Eintrag ist per Binärsuche auffindbar, auch nach vielen kurzen Warmstarts.
#[derive(Default)]
struct History(std::collections::VecDeque<(u64, u64, u64)>);
impl History {
    fn push(&mut self, a: u64, b: u64) {
        while self
            .0
            .front()
            .is_some_and(|x| x.1 <= a.saturating_sub(WINDOW))
        {
            self.0.pop_front();
        }
        let before = self.0.back().map_or(0, |&(s, e, p)| p + (e - s));
        self.0.push_back((a, b, before));
    }
    fn used(&self, left: u64) -> u64 {
        let Some(&(s, e, p)) = self.0.back() else {
            return 0;
        };
        if e <= left {
            return 0;
        }
        let i = self.0.partition_point(|x| x.1 <= left);
        let (a, _, before) = self.0[i];
        p + (e - s) - before - left.saturating_sub(a)
    }
}
pub struct Budget {
    history: HashMap<u64, History>,
    log: File,
    kurz: Option<(u64, u64, u64)>,
    pub origin: u64,
}
impl Budget {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("zeitbuch");
        let log = File::options().create(true).append(true).open(&path)?;
        let mut b = Self {
            history: HashMap::new(),
            log,
            kurz: None,
            origin: 0,
        };
        let bytes = fs::read(&path)?;
        let complete = bytes.iter().rposition(|b| *b == 10).map_or(0, |i| i + 1);
        if complete < bytes.len() {
            File::options()
                .write(true)
                .open(&path)?
                .set_len(complete as u64)?
        }
        for line in std::str::from_utf8(&bytes[..complete])
            .map_err(io::Error::other)?
            .lines()
        {
            if let Some(extra) = line.strip_prefix("+ ") {
                let (model, end) = extra
                    .split_once(' ')
                    .ok_or_else(|| io::Error::other("Zeitnachtrag"))?;
                let m = model.parse::<u64>().map_err(io::Error::other)?;
                let e = end.parse::<u64>().map_err(io::Error::other)?;
                let last = b
                    .history
                    .get_mut(&m)
                    .and_then(|v| v.0.back_mut())
                    .ok_or_else(|| io::Error::other("Buchung fehlt"))?;
                last.1 = last.1.max(e);
                b.origin = b.origin.max(e);
                continue;
            }
            let bonus = line.starts_with("* ");
            let v = line
                .strip_prefix("* ")
                .unwrap_or(line)
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(io::Error::other)?;
            let [model, start, end] = v[..] else {
                return Err(io::Error::other("Zeitbuch beschädigt"));
            };
            // Gleicher Beginn: Das Fenster wurde mit der tatsächlichen Dauer geschlossen.
            if let Some(v) = b.history.get_mut(&model).and_then(|h| h.0.back_mut()) {
                if v.0 == start && end > start {
                    v.1 = end;
                    b.origin = b.origin.max(end);
                    continue;
                }
            }
            if !b.allowed(model, start, end.saturating_sub(start), bonus) {
                return Err(io::Error::other("Zeitfolge ungültig"));
            }
            b.origin = b.origin.max(start);
            let h = b.history.entry(model).or_default();
            h.push(start, end);
        }
        Ok(b)
    }
    // Pro Modell höchstens ein laufendes Zeitfenster. Während eines neuen
    // Intervalls steigt die Summe höchstens linear und fällt nie. Ende genügt.
    pub fn fits(&self, m: u64, t: u64, d: u64) -> bool {
        self.allowed(m, t, d, false)
    }
    pub fn allowed(&self, m: u64, t: u64, d: u64, bonus: bool) -> bool {
        let Some(end) = t.checked_add(d) else {
            return false;
        };
        if d == 0 || d > if bonus { EXTRA } else { LIMIT } {
            return false;
        }
        self.history.get(&m).is_none_or(|h| {
            h.0.back().is_none_or(|x| x.1 <= t)
                && (bonus || h.used(end.saturating_sub(WINDOW)) <= LIMIT - d)
        })
    }
    pub fn flush_pause(&mut self) -> io::Result<()> {
        if let Some((m, a, b)) = self.kurz.take() {
            self.log.write_all(format!("{m} {a} {b}\n").as_bytes())?;
        }
        Ok(())
    }
    pub fn stop(&mut self, model: u64, t: u64) -> io::Result<()> {
        self.flush_pause()?;
        if let Some((_, end, _)) = self.history.get_mut(&model).and_then(|h| h.0.back_mut()) {
            if t > *end {
                self.log.write_all(format!("+ {model} {t}\n").as_bytes())?;

                *end = t
            }
        }
        Ok(())
    }
    pub fn pause(&mut self, m: u64, t: u64) -> io::Result<()> {
        self.flush_pause()?;
        let v = self
            .history
            .get_mut(&m)
            .and_then(|h| h.0.back_mut())
            .ok_or_else(|| io::Error::other("Buchung fehlt"))?;
        let end = t.max(v.0 + 1);
        if end > v.1 {
            return self.stop(m, end);
        }
        // Nur eine Verkürzung darf auf die nächste Buchung warten.
        // Bei Abbruch bleibt damit höchstens das volle Fenster berechnet.
        if end < v.1 {
            v.1 = end;
            self.kurz = Some((m, v.0, end));
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn charge(&mut self, m: u64, t: u64, d: u64) -> io::Result<u64> {
        self.book(m, t, d, false)
    }
    pub fn book(&mut self, m: u64, t: u64, d: u64, bonus: bool) -> io::Result<u64> {
        if !self.allowed(m, t, d, bonus) {
            return Err(io::Error::other("Zeitbudget"));
        }
        let end = t + d;
        let marker = if bonus { "* " } else { "" };
        let eintrag = match self.kurz.take() {
            Some((alt, a, b)) => format!("{alt} {a} {b}\n{marker}{m} {t} {end}\n"),
            None => format!("{marker}{m} {t} {end}\n"),
        };
        self.log.write_all(eintrag.as_bytes())?;
        let h = self.history.entry(m).or_default();
        h.push(t, end);
        Ok(end)
    }
    /// Ersetzt die volle Buchung durch die tatsächliche Dauer. Erst nach belegtem Stillstand.
    pub fn close(&mut self, m: u64, start: u64, end: u64) -> io::Result<()> {
        self.log
            .write_all(format!("{m} {start} {end}\n").as_bytes())?;
        if let Some(v) = self.history.get_mut(&m).and_then(|h| h.0.back_mut()) {
            if v.0 == start {
                v.1 = end;
            }
        }
        Ok(())
    }
    /// Größte jetzt mögliche Dauer bis zum Wunsch, 0 ohne Restzeit.
    pub fn rest(&self, m: u64, t: u64, wunsch: u64) -> u64 {
        if self.fits(m, t, wunsch.min(LIMIT)) {
            return wunsch.min(LIMIT);
        }
        let (mut ja, mut nein) = (0, wunsch.min(LIMIT) + 1);
        while nein - ja > 1 {
            let d = ja + (nein - ja) / 2;
            if self.fits(m, t, d) {
                ja = d
            } else {
                nein = d
            }
        }
        ja
    }
    /// Zeit, bis diese Dauer wieder möglich ist.
    pub fn warten(&self, m: u64, t: u64, dauer: u64) -> u64 {
        let ende = self
            .history
            .get(&m)
            .and_then(|h| h.0.back())
            .map_or(0, |v| v.1.saturating_sub(t));
        let (mut nein, mut ja) = (0, ende + WINDOW);
        while ja - nein > 1 {
            let w = nein + (ja - nein) / 2;
            if self.fits(m, t + w, dauer) {
                ja = w
            } else {
                nein = w
            }
        }
        ja
    }
}
#[test]
fn gleitend_und_neustart() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("zeit-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let mut b = Budget::open(&dir)?;
    b.charge(1, 1000, 120000)?;
    assert!(!b.fits(1, 2000, 1));
    assert!(b.fits(2, 2000, LIMIT));
    b.charge(1, 121000, 60000)?;
    drop(b);
    let b = Budget::open(&dir)?;
    assert!(!b.fits(1, 600999, 1));
    assert!(b.fits(1, 601000, LIMIT));
    assert!(!b.fits(1, 900000, LIMIT + 1));
    drop(b);
    fs::remove_dir_all(dir)
}
#[test]
fn abgebrochener_nachtrag() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("journal-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    fs::write(dir.join("zeitbuch"), "42 100 110\n+ 42 200100\n43 100")?;
    let mut b = Budget::open(&dir)?;
    assert!(!b.fits(42, 200101, 1));
    b.charge(43, 200102, 10)?;
    drop(b);
    let b = Budget::open(&dir)?;
    assert_eq!(b.origin, 200102);
    drop(b);
    fs::remove_dir_all(dir)
}

#[test]
fn warme_verkuerzung_und_wiederanlauf() -> io::Result<()> {
    let d = std::env::temp_dir().join(format!("kurz-{}-{}", std::process::id(), now()));
    fs::create_dir(&d)?;
    let mut b = Budget::open(&d)?;
    b.charge(1, 1, 180000)?;
    b.pause(1, 2)?;
    assert!(!Budget::open(&d)?.fits(1, 2, 1));
    b.charge(1, 2, 10)?;
    drop(b);
    let b = Budget::open(&d)?;
    assert_eq!(b.rest(1, 12, LIMIT), LIMIT - 11);
    drop(b);
    fs::remove_dir_all(d)
}
