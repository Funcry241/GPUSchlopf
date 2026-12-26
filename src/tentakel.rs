//! TENTAKEL 1.1. Eine Leitung pro Auftrag. Abfragen dürfen eigene Leitungen verwenden.
use super::*;
use std::time::{Duration, Instant};
pub const VERSION: &str = "1.1.0";
pub const FRIST: Duration = Duration::from_secs(3);
pub(crate) const HELLO: Frame = [0, 5, 1, 1, 0, 0, 0, 0];
pub(crate) const READ_ONLY: Frame = [0, 5, 1, 1, 0, 1, 0, 0];
pub(crate) const OLD: Frame = [0, 5, 1, 0, 0, 0, 0, 0];
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Ungültige TENTAKEL-Antwort oder Kennung",
    )
}
fn lost() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "Keine bestätigte TENTAKEL-Antwort. Status klären.",
    )
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub client_id: u64,
    pub auftrag_id: Option<u64>,
    pub zustand: &'static str,
    pub grund: &'static str,
    pub gueltig_ms: u64,
    pub auftragsstatus: Option<&'static str>,
    pub ressourcen_frei: Option<bool>,
    pub ergebnis_verfuegbar: Option<bool>,
    pub schritt: u64,
}
fn flag(n: u64) -> io::Result<Option<bool>> {
    match n {
        0 => Ok(Some(false)),
        1 => Ok(Some(true)),
        2 => Ok(None),
        _ => Err(invalid()),
    }
}
impl Status {
    pub fn decode(client_id: u64, auftrag_id: Option<u64>, f: Frame) -> io::Result<Self> {
        let [code, z, g, gueltig_ms, p, r, v, schritt] = f;
        if code != 0
            || client_id == 0
            || auftrag_id == Some(0)
            || gueltig_ms == 0
            || gueltig_ms > 5000
            || auftrag_id.is_some() != (p != 0)
        {
            return Err(invalid());
        }
        let (zustand, grund) = match (z, g) {
            (1, 1) => ("bereit", "funktionspruefung_ok"),
            (2, 5) if p == 3 => ("laeuft", "eigener_auftrag"),
            (3, 2) => ("eingeschraenkt", "belegt"),
            (3, 4) if p == 2 => ("eingeschraenkt", "wartet"),
            (3, 7) if r == 0 => ("eingeschraenkt", "freigabe_offen"),
            (4, 3) => ("fehler", "keine_karte"),
            (4, 6) if p == 6 => ("fehler", "annahme_unklar"),
            _ => return Err(invalid()),
        };
        let auftragsstatus = match p {
            0 if r == 2 && v == 2 && schritt == 0 => None,
            1 if r == 1 && v == 0 && schritt == 0 => Some("nicht_angenommen"),
            2 if r == 0 && v == 0 && matches!(g, 3 | 4) => Some("wartet"),
            3 if r == 0 && v == 0 && schritt != 0 && (z == 2 || z == 4) => Some("laeuft"),
            4 if v <= 1 && schritt > 0 && (r == 1 || (r == 0 && matches!(g, 3 | 7))) => {
                Some("abgeschlossen")
            }
            5 if v == 0 && (r == 1 || (r == 0 && matches!(g, 3 | 7))) => Some("abgebrochen"),
            6 if g == 6 && v == 2 && ((r == 2 && schritt == 0) || (r <= 1 && schritt != 0)) => {
                Some("unbekannt")
            }
            _ => return Err(invalid()),
        };
        Ok(Self {
            client_id,
            auftrag_id,
            zustand,
            grund,
            gueltig_ms,
            auftragsstatus,
            ressourcen_frei: flag(r)?,
            ergebnis_verfuegbar: flag(v)?,
            schritt,
        })
    }
    pub fn json(&self) -> String {
        let boolean = |x: Option<bool>| x.map_or("null", |b| if b { "true" } else { "false" });
        let id = self
            .auftrag_id
            .map_or_else(|| "null".to_owned(), |i| format!(r#""{i}""#));
        let phase = self
            .auftragsstatus
            .map_or_else(|| "null".to_owned(), |s| format!(r#""{s}""#));
        format!(
            r#"{{"api":"tentakel","version":"{VERSION}","client_id":"{}","auftrag_id":{id},"zustand":"{}","grund":"{}","gueltig_ms":{},"auftragsstatus":{phase},"ressourcen_frei":{},"ergebnis_verfuegbar":{},"schritt":{}}}"#,
            self.client_id,
            self.zustand,
            self.grund,
            self.gueltig_ms,
            boolean(self.ressourcen_frei),
            boolean(self.ergebnis_verfuegbar),
            self.schritt
        )
    }
}
pub struct Leitung {
    pub sitzung: u64,
    pub generation: u64,
    tx: Option<mpsc::SyncSender<Frame>>,
    rx: mpsc::Receiver<io::Result<Frame>>,
}
impl Leitung {
    pub fn verbinden(dir: &Path) -> io::Result<Self> {
        Self::connect_mode(dir, HELLO)
    }
    fn connect_mode(dir: &Path, hello: Frame) -> io::Result<Self> {
        let path = dir.join("adresse");
        Self::open(hello, move || {
            let name = fs::read_to_string(path)?;
            if !name
                .strip_prefix("gpuschlopf-")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(invalid());
            }
            let mut attempts = 0;
            loop {
                match Stream::connect(name.as_str().to_ns_name::<GenericNamespaced>()?) {
                    Err(e) if e.raw_os_error() == Some(231) && attempts < 20 => {
                        attempts += 1;
                        thread::sleep(Duration::from_millis(10));
                    }
                    result => return result,
                }
            }
        })
    }
    fn open<S: Read + Write>(
        hello: Frame,
        connect: impl FnOnce() -> io::Result<S> + Send + 'static,
    ) -> io::Result<Self> {
        let (tx, requests) = mpsc::sync_channel(1);
        let (answers, rx) = mpsc::channel();
        thread::Builder::new()
            .name("TENTAKEL".into())
            .spawn(move || {
                let mut s = match connect() {
                    Ok(s) => s,
                    Err(e) => {
                        let _ = answers.send(Err(e));
                        return;
                    }
                };
                for frame in requests {
                    let result = write(&mut s, frame).and_then(|_| read(&mut s));
                    let stop = result.is_err();
                    if answers.send(result).is_err() || stop {
                        break;
                    }
                }
            })?;
        let mut conn = Self {
            sitzung: 0,
            generation: 0,
            tx: Some(tx),
            rx,
        };
        let [0, 5, generation, sitzung, 1, 1, 0, mode] = conn.send(hello, FRIST)? else {
            return Err(invalid());
        };
        if mode != hello[5] || sitzung == 0 || generation == 0 {
            return Err(invalid());
        }
        conn.sitzung = sitzung;
        conn.generation = generation;
        Ok(conn)
    }
    fn send(&mut self, frame: Frame, limit: Duration) -> io::Result<Frame> {
        let tx = self.tx.take().ok_or_else(lost)?;
        tx.try_send(frame).map_err(|_| lost())?;
        let reply = self.rx.recv_timeout(limit).map_err(|_| lost())??;
        self.tx = Some(tx);
        Ok(reply)
    }
    /// Operationen und Antwortcodes siehe TENTAKEL.md. Nur Code 0 ist eine Zusage.
    pub fn aufruf(&mut self, frame: Frame) -> io::Result<Frame> {
        if !(20..=27).contains(&frame[0]) {
            return Err(invalid());
        }
        let r = self.send(frame, FRIST)?;
        let valid = match r[0] {
            0 => match frame[0] {
                20 => Status::decode(frame[1], (frame[2] != 0).then_some(frame[2]), r).is_ok(),
                21 => {
                    r[1] != 0
                        && r[2] != 0
                        && r[3] < 3
                        && frame[4 + r[3] as usize] == r[2]
                        && (r[4] | r[5]) != 0
                        && r[6] >= r[2]
                        && r[7] == 0
                }
                22 => r[1] != 0 && r[2..] == [0; 6],
                23 => {
                    frame[5] > 0
                        && (frame[5]..=frame[4].min(180_000)).contains(&r[1])
                        && r[3..] == [0; 5]
                }
                25 => r[2..] == [0; 6],
                _ => r[1..] == [0; 7],
            },
            3 => frame[0] == 23 && r[2..] == [0; 6],
            1 | 5 => r[1..] == [0; 7],
            2 => matches!(frame[0], 21 | 23) && r[1..] == [0; 7],
            4 => matches!(frame[0], 21..=24) && r[1..] == [0; 7],
            _ => false,
        };
        if !valid {
            self.tx = None;
            return Err(invalid());
        }
        Ok(r)
    }
    pub fn status_v1(&mut self, client: u64, job: Option<u64>) -> io::Result<Status> {
        self.status(client, job, FRIST)
    }
    fn status(&mut self, c: u64, j: Option<u64>, limit: Duration) -> io::Result<Status> {
        if c == 0 || j == Some(0) || limit.is_zero() {
            return Err(invalid());
        }
        let r = self.send([20, c, j.unwrap_or_default(), 0, 0, 0, 0, 0], limit)?;
        Status::decode(c, j, r).inspect_err(|_| {
            self.tx = None;
        })
    }
}
/// Wiederverwendbare Leseleitung ohne Arbeitsoperationen, Timer oder Wiederholungen.
pub struct Statusleitung(Leitung);
impl Statusleitung {
    pub fn verbinden(dir: &Path) -> io::Result<Self> {
        Leitung::connect_mode(dir, READ_ONLY).map(Self)
    }
    pub fn generation(&self) -> u64 {
        self.0.generation
    }
    pub fn status_v1(&mut self, client: u64, job: Option<u64>) -> io::Result<Status> {
        self.0.status_v1(client, job)
    }
}
pub fn status_v1(client_id: u64, auftrag_id: Option<u64>) -> io::Result<Status> {
    let t = Instant::now();
    let mut conn = Leitung::connect_mode(&home()?, READ_ONLY)?;
    conn.status(
        client_id,
        auftrag_id,
        FRIST.checked_sub(t.elapsed()).ok_or_else(lost)?,
    )
}
#[cfg(test)]
mod tests;
