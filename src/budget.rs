use super::*;
use std::collections::HashMap;
const WINDOW: u64 = 600_000;
pub const LIMIT: u64 = 180_000;
pub struct Budget {
    history: HashMap<u64, Vec<(u64, u64)>>,
    log: File,
}
impl Budget {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("zeitbuch");
        let log = File::options().create(true).append(true).open(&path)?;
        let mut b = Self {
            history: HashMap::new(),
            log,
        };
        for line in fs::read_to_string(&path)?.lines() {
            let v = line
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(io::Error::other)?;
            let [model, start, end] = v[..] else {
                return Err(io::Error::other("Zeitbuch beschädigt"));
            };
            if !b.fits(model, start, end.saturating_sub(start)) {
                return Err(io::Error::other("Zeitfolge ungültig"));
            }
            b.history.entry(model).or_default().push((start, end));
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
    pub fn charge(&mut self, m: u64, t: u64, d: u64) -> io::Result<u64> {
        if !self.fits(m, t, d) {
            return Err(io::Error::other("Zeitbudget"));
        }
        let end = t + d;
        writeln!(self.log, "{m} {t} {end}")?;
        let h = self.history.entry(m).or_default();
        h.retain(|&(_, b)| b > t.saturating_sub(WINDOW));
        h.push((t, end));
        Ok(end)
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
