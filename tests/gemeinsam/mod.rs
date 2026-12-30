//! Steuert den Dienst und sein Buch in Blood über das Prüfprogramm `probe`.
//! Vorher `blood build gpuschlopf.probe.main`, siehe blood/README.md.
#![allow(dead_code)]
use gpuschlopf::{Card, Client, Frame};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn probe() -> PathBuf {
    let p = std::env::var_os("GPUSCHLOPF_PROBE").map_or_else(
        || {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/blood/probe")
                .with_extension(std::env::consts::EXE_EXTENSION)
        },
        PathBuf::from,
    );
    assert!(
        p.exists(),
        "{} fehlt, zuerst nach blood/README.md bauen",
        p.display()
    );
    p
}
fn worte(out: &mut impl Write, w: &[u64]) -> io::Result<()> {
    for x in w {
        out.write_all(&x.to_le_bytes())?;
    }
    Ok(())
}
fn wort(r: &mut impl Read) -> io::Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}
fn karte(out: &mut impl Write, c: &Card) -> io::Result<()> {
    worte(
        out,
        &[
            c.bus,
            c.free,
            c.total,
            c.load,
            c.temp.map_or(u64::MAX, u64::from),
            c.display as u64,
            (c.uuid >> 64) as u64,
            c.uuid as u64,
        ],
    )
}
/// Das Buch des Dienstes ohne Leitung und Sensor, mit vorgegebener Uhr.
pub struct Buch {
    kind: Child,
    aus: Option<BufWriter<ChildStdin>>,
    ein: BufReader<ChildStdout>,
}
impl Buch {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let mut kind = Command::new(probe())
            .arg("buch")
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut b = Self {
            aus: kind.stdin.take().map(BufWriter::new),
            ein: BufReader::new(kind.stdout.take().unwrap()),
            kind,
        };
        b.antwort()?;
        Ok(b)
    }
    fn antwort(&mut self) -> io::Result<Frame> {
        let status = wort(&mut self.ein)?;
        let mut f = [0; 8];
        for x in &mut f {
            *x = wort(&mut self.ein)?;
        }
        if status == 0 {
            Ok(f)
        } else {
            Err(io::Error::other("Buch angehalten"))
        }
    }
    fn ruf(&mut self, k: [u64; 4], rest: Option<(Frame, &[Card])>) -> io::Result<Frame> {
        let aus = self.aus.as_mut().unwrap();
        worte(aus, &k)?;
        worte(aus, &[0; 4])?;
        if let Some((f, cards)) = rest {
            worte(aus, &f)?;
            for c in cards {
                karte(aus, c)?;
            }
        }
        aus.flush()?;
        self.antwort()
    }
    pub fn handle(&mut self, id: u64, f: Frame, cards: &[Card], t: u64) -> io::Result<Frame> {
        self.ruf([1, id, t, cards.len() as u64], Some((f, cards)))
    }
    pub fn dispatch(&mut self, id: u64, f: Frame, cards: &[Card], t: u64) -> io::Result<Frame> {
        self.ruf([2, id, t, cards.len() as u64], Some((f, cards)))
    }
    pub fn reap(&mut self) -> io::Result<()> {
        self.ruf([3, 0, 0, 0], None).map(drop)
    }
    pub fn pending(&mut self, bus: u64) -> u64 {
        self.ruf([4, bus, 0, 0], None).unwrap()[0]
    }
    pub fn tick(&mut self) -> u64 {
        self.ruf([5, 0, 0, 0], None).unwrap()[0]
    }
    pub fn platz_abgleichen(&mut self, t: u64) -> io::Result<()> {
        self.ruf([6, 0, t, 0], None).map(drop)
    }
    pub fn rechnet(&mut self, modell: u64) -> bool {
        self.ruf([7, modell, 0, 0], None).unwrap()[0] != 0
    }
    pub fn rest(&mut self, modell: u64, t: u64, wunsch: u64) -> u64 {
        self.ruf([8, modell, t, wunsch], None).unwrap()[0]
    }
    /// Nur beobachten. Ein Abgleich würde den zu prüfenden Platz selbst freigeben.
    pub fn baum_leer(&mut self, id: u64) -> bool {
        self.ruf([9, id, 0, 0], None).unwrap()[0] == 1
    }
    pub fn fits(&mut self, modell: u64, t: u64, dauer: u64) -> bool {
        self.rest(modell, t, dauer) == dauer
    }
    /// Harter Abbruch, wie über den Task-Manager.
    pub fn abschiessen(mut self) {
        self.kind.kill().unwrap();
    }
}
impl Drop for Buch {
    fn drop(&mut self) {
        // Das Ende der Eingabe beendet das Programm, danach sind alle Dateien frei.
        self.aus.take();
        let _ = self.kind.wait();
    }
}
/// Der vollständige Dienst mit vorgegebenen Karten. Endet mit dem Wert.
pub struct Dienst(Child);
impl Dienst {
    pub fn neu(dir: &Path, sense: impl FnMut() -> Vec<Card> + Send + 'static) -> Self {
        let d = starten(dir, sense, Stdio::inherit());
        let t = Instant::now();
        while !fs::read(dir.join("adresse")).is_ok_and(|a| !a.is_empty()) {
            assert!(
                t.elapsed() < Duration::from_secs(10),
                "Dienst startet nicht"
            );
            thread::sleep(Duration::from_millis(5));
        }
        d
    }
}
impl Drop for Dienst {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn starten(
    dir: &Path,
    mut sense: impl FnMut() -> Vec<Card> + Send + 'static,
    fehler: Stdio,
) -> Dienst {
    let mut kind = Command::new(probe())
        .arg("dienst")
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fehler)
        .spawn()
        .unwrap();
    let mut aus = BufWriter::new(kind.stdin.take().unwrap());
    let mut ein = kind.stdout.take().unwrap();
    thread::spawn(move || {
        while ein.read_exact(&mut [0]).is_ok() {
            let cards = sense();
            let mut senden = || {
                worte(&mut aus, &[cards.len() as u64])?;
                for c in &cards {
                    karte(&mut aus, c)?;
                }
                aus.flush()
            };
            if senden().is_err() {
                break;
            }
        }
    });
    Dienst(kind)
}
/// Rückgabewert und Meldung eines Dienstes, der nicht in Betrieb geht.
pub fn abbruch(dir: &Path) -> (Option<i32>, String) {
    let mut d = starten(dir, Vec::new, Stdio::piped());
    let mut text = String::new();
    let mut e = d.0.stderr.take().unwrap();
    e.read_to_string(&mut text).unwrap();
    (d.0.wait().unwrap().code(), text.trim().to_owned())
}
pub fn ordner(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!(
        "{name}-{}-{}-{}",
        std::process::id(),
        gpuschlopf::now(),
        N.fetch_add(1, Relaxed)
    ));
    fs::create_dir(&d).unwrap();
    d
}
/// Sperrdatei eines verbundenen Clients.
pub fn acquire(dir: &Path, id: u64) -> io::Result<File> {
    let f = File::options()
        .create_new(true)
        .write(true)
        .open(dir.join(format!("client-{id}")))?;
    f.try_lock().map_err(io::Error::other)?;
    Ok(f)
}
/// Wartet auf seine Eingabe, wie der Aufseher des Ollama-Servers.
pub fn modellprozess() -> Child {
    Command::new(if cfg!(windows) { "findstr" } else { "cat" })
        .args(cfg!(windows).then_some("x"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}
/// Beendet den Modellprozess samt Konsolenbegleiter.
pub fn ende(mut k: Child) {
    k.kill().unwrap();
    k.wait().unwrap();
    if cfg!(windows) {
        thread::sleep(Duration::from_millis(300));
    }
}
/// Lagebild lesen. `None` heißt nur, dass der Dienst gerade schreibt.
pub fn lage(c: &Client) -> [u64; 63] {
    let frist = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(r) = c.snapshot() {
            return r;
        }
        assert!(Instant::now() < frist, "kein Lagebild");
        thread::yield_now();
    }
}
