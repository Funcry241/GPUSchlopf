use super::*;
use std::collections::HashMap;
const WINDOW: u64 = 600_000;
pub const LIMIT: u64 = 180_000;
pub struct Budget {
    history: HashMap<u64, Vec<(u64, u64)>>,
    log: File,
    pub origin: u64,
}
impl Budget {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("zeitbuch");
        let log = File::options().create(true).append(true).open(&path)?;
        let mut b = Self {
            history: HashMap::new(),
            log,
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
                    .and_then(|v| v.last_mut())
                    .ok_or_else(|| io::Error::other("Buchung fehlt"))?;
                last.1 = last.1.max(e);
                b.origin = b.origin.max(e);
                continue;
            }
            let v = line
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(io::Error::other)?;
            let [model, start, end] = v[..] else {
                return Err(io::Error::other("Zeitbuch beschädigt"));
            };
            // Gleicher Beginn: Das Fenster wurde mit der tatsächlichen Dauer geschlossen.
            if let Some(v) = b.history.get_mut(&model).and_then(|h| h.last_mut()) {
                if v.0 == start && end > start {
                    v.1 = end;
                    b.origin = b.origin.max(end);
                    continue;
                }
            }
            if !b.fits(model, start, end.saturating_sub(start)) {
                return Err(io::Error::other("Zeitfolge ungültig"));
            }
            b.origin = b.origin.max(start);
            let h = b.history.entry(model).or_default();
            h.retain(|&(_, b)| b > start.saturating_sub(WINDOW));
            h.push((start, end));
        }
        Ok(b)
    }
    // Pro Modell höchstens ein laufendes Zeitfenster. Während eines neuen
    // Intervalls steigt die Summe höchstens linear und fällt nie. Ende genügt.
    pub fn fits(&self, m: u64, t: u64, d: u64) -> bool {
        if !(1..=LIMIT).contains(&d) || t.checked_add(d).is_none() {
            return false;
        }
        let left = (t + d).saturating_sub(WINDOW);
        let mut used = d;
        if let Some(h) = self.history.get(&m) {
            for &(a, b) in h.iter().rev() {
                if b > t {
                    return false;
                }
                if b <= left {
                    break;
                }
                used += b - a.max(left);
                if used > LIMIT {
                    return false;
                }
            }
        }
        true
    }
    pub fn stop(&mut self, model: u64, t: u64) -> io::Result<()> {
        if let Some((_, end)) = self.history.get_mut(&model).and_then(|h| h.last_mut()) {
            if t > *end {
                self.log.write_all(format!("+ {model} {t}\n").as_bytes())?;

                *end = t
            }
        }
        Ok(())
    }
    pub fn charge(&mut self, m: u64, t: u64, d: u64) -> io::Result<u64> {
        if !self.fits(m, t, d) {
            return Err(io::Error::other("Zeitbudget"));
        }
        let end = t + d;
        self.log.write_all(format!("{m} {t} {end}\n").as_bytes())?;

        let h = self.history.entry(m).or_default();
        h.retain(|&(_, b)| b > t.saturating_sub(WINDOW));
        h.push((t, end));
        Ok(end)
    }
    /// Ersetzt die volle Buchung durch die tatsächliche Dauer. Erst nach belegtem Stillstand.
    pub fn close(&mut self, m: u64, start: u64, end: u64) -> io::Result<()> {
        self.log
            .write_all(format!("{m} {start} {end}\n").as_bytes())?;
        if let Some(v) = self.history.get_mut(&m).and_then(|h| h.last_mut()) {
            if v.0 == start {
                v.1 = end;
            }
        }
        Ok(())
    }
    /// Größte jetzt mögliche Dauer bis zum Wunsch, 0 ohne Restzeit.
    pub fn rest(&self, m: u64, t: u64, wunsch: u64) -> u64 {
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
            .and_then(|h| h.last())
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
