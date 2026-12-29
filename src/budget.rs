use super::*;
use std::collections::HashMap;
use std::io::{BufRead, Seek, SeekFrom};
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
        if let Some(&(first, _, base)) = self.0.front() {
            if left <= first {
                return p + (e - s) - base;
            }
        }
        let i = self.0.partition_point(|x| x.1 <= left);
        let (a, _, before) = self.0[i];
        p + (e - s) - before - left.saturating_sub(a)
    }
}
/// Ein Schreiber unter der Instanzsperre. Ein Nullrest ohne Zeilenumbruch
/// ist auch für r17 ein unvollständiges Ende. Keine gepufferten Quittungen.
struct Zeitbuch {
    datei: File,
    ende: u64,
    frei: usize,
}
impl Zeitbuch {
    fn schreiben(&mut self, data: &[u8]) -> io::Result<()> {
        const BLOCK: usize = 16384;
        if data.len() > self.frei {
            // Einmal die ganze folgende Fläche beschreiben. Die häufigen
            // kleinen Einträge ändern danach weder Dateilänge noch Belegung.
            self.datei.write_all(&[0; BLOCK])?;
            self.datei.seek(SeekFrom::Start(self.ende))?;
            self.frei = BLOCK;
        }
        self.datei.write_all(data)?;
        self.ende += data.len() as u64;
        self.frei -= data.len();
        Ok(())
    }
}
impl Drop for Zeitbuch {
    fn drop(&mut self) {
        if self.frei != 0 {
            // Bei Abbruch oder gesperrtem Dateiende räumt der nächste Start auf.
            let _ = self.datei.set_len(self.ende);
        }
    }
}

pub struct Budget {
    history: HashMap<u64, History>,
    log: Zeitbuch,
    kurz: Option<(u64, u64, u64)>,
    pub origin: u64,
}
impl Budget {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let path = dir.join("zeitbuch");
        let log = Zeitbuch {
            datei: File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)?,
            ende: 0,
            frei: 0,
        };
        let mut b = Self {
            history: HashMap::new(),
            log,
            kurz: None,
            origin: 0,
        };
        let mut reader = io::BufReader::with_capacity(65536, File::open(&path)?);
        let mut buf = Vec::with_capacity(128);
        let mut complete = 0;
        loop {
            buf.clear();
            let n = reader.read_until(b'\n', &mut buf)?;
            if n == 0 {
                break;
            }
            if buf.last() != Some(&b'\n') {
                File::options().write(true).open(&path)?.set_len(complete)?;
                break;
            }
            complete += n as u64;
            let raw = std::str::from_utf8(&buf[..n - 1]).map_err(io::Error::other)?;
            let line = raw.strip_suffix('\r').unwrap_or(raw);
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
            let mut fields = line.strip_prefix("* ").unwrap_or(line).split_whitespace();
            let mut zahl = || {
                fields
                    .next()
                    .ok_or_else(|| io::Error::other("Zeitbuch beschädigt"))?
                    .parse::<u64>()
                    .map_err(io::Error::other)
            };
            let (model, start, end) = (zahl()?, zahl()?, zahl()?);
            if fields.next().is_some() {
                return Err(io::Error::other("Zeitbuch beschädigt"));
            }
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
        b.log.datei.seek(SeekFrom::Start(complete))?;
        b.log.ende = complete;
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
    /// Sechs u64 mit Trennzeichen und Bonusmarkierung passen in 128 Byte.
    /// Der vollständige Eintrag wird vor der Antwort geschrieben.
    fn eintrag(&mut self, args: std::fmt::Arguments<'_>) -> io::Result<()> {
        let mut bytes = [0u8; 128];
        let mut rest = &mut bytes[..];
        rest.write_fmt(args)?;
        let n = 128 - rest.len();
        self.log.schreiben(&bytes[..n])
    }
    pub fn flush_pause(&mut self) -> io::Result<()> {
        if let Some((m, a, b)) = self.kurz.take() {
            self.eintrag(format_args!("{m} {a} {b}\n"))?;
        }
        Ok(())
    }
    pub fn stop(&mut self, model: u64, t: u64) -> io::Result<()> {
        self.flush_pause()?;
        if let Some((_, end, _)) = self.history.get_mut(&model).and_then(|h| h.0.back_mut()) {
            if t > *end {
                self.log.schreiben(format!("+ {model} {t}\n").as_bytes())?;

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
        match self.kurz.take() {
            Some((alt, a, b)) => {
                self.eintrag(format_args!("{alt} {a} {b}\n{marker}{m} {t} {end}\n"))?
            }
            None => self.eintrag(format_args!("{marker}{m} {t} {end}\n"))?,
        }
        let h = self.history.entry(m).or_default();
        h.push(t, end);
        Ok(end)
    }
    /// Ersetzt die volle Buchung durch die tatsächliche Dauer. Erst nach belegtem Stillstand.
    pub fn close(&mut self, m: u64, start: u64, end: u64) -> io::Result<()> {
        self.eintrag(format_args!("{m} {start} {end}\n"))?;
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

#[test]
fn maximale_zeile_und_defektes_ende() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("lang-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let path = dir.join("zeitbuch");
    let mut b = Budget::open(&dir)?;
    let m = u64::MAX;
    b.kurz = Some((m, m - 2, m - 1));
    b.book(m, m - 1, 1, true)?;
    drop(b);
    let text = format!("{m} {} {}\n* {m} {} {m}\n", m - 2, m - 1, m - 1);
    assert_eq!(text.len(), 128);
    assert_eq!(fs::read(&path)?, text.as_bytes());
    fs::write(&path, b"1 0 1\r\n1 1 2\n\xff")?;
    drop(Budget::open(&dir)?);
    assert_eq!(fs::read(&path)?, b"1 0 1\r\n1 1 2\n");
    fs::write(&path, b"1 0 1 2\n")?;
    assert!(Budget::open(&dir).is_err());
    fs::remove_dir_all(dir)
}

#[test]
fn zeitbuch_blockwechsel_und_ungeplanter_abbruch() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("rest-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let path = dir.join("zeitbuch");
    let mut b = Budget::open(&dir)?;
    let mut erwartet = String::new();
    for i in 1..=5000 {
        b.charge(42, i * 10, 8)?;
        erwartet.push_str(&format!("42 {} {}\n", i * 10, i * 10 + 8));
    }
    let bytes = fs::read(&path)?;
    assert!(bytes.starts_with(erwartet.as_bytes()));
    let rest = &bytes[erwartet.len()..];
    assert!(!rest.is_empty() && rest.iter().all(|v| *v == 0));
    drop(b);
    // Ein abgebrochener letzter Schreibvorgang lässt Daten vor dem Nullrest.
    let mut abbruch = bytes;
    abbruch[erwartet.len()..][..4].copy_from_slice(b"42 5");
    fs::write(&path, abbruch)?;
    let mut b = Budget::open(&dir)?;
    assert!(!b.fits(42, 50001, 2));
    b.charge(42, 50010, 1)?;
    drop(b);
    erwartet.push_str("42 50010 50011\n");
    assert_eq!(fs::read(&path)?, erwartet.as_bytes());
    fs::remove_dir_all(dir)
}
