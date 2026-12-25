//! Lokale Steuerleitung. Alle Größen in MiB, Zeiten in ms.
mod baum;
mod boot;
mod budget;
mod diagnose;
#[cfg(windows)]
mod kanal;
mod learn;
mod ledger;
pub mod leitung;
mod plan;
mod prozess;
use interprocess::local_socket::{prelude::*, GenericNamespaced, ListenerOptions, Stream};
use memmap2::{Mmap, MmapMut};
pub use plan::{Job, Plan};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering::SeqCst},
        mpsc,
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
pub fn home() -> io::Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        })
        .ok_or_else(|| io::Error::other("Benutzerverzeichnis fehlt"))?,
    )
    .join(".gpuschlopf"))
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Card {
    pub bus: u64,
    pub free: u64,
    pub total: u64,
    pub load: u64,
    pub temp: Option<u32>,
    pub display: bool,
    /// Gerätekennung des Treibers, 0 falls unbekannt.
    pub uuid: u128,
}
pub type Frame = [u64; 8];
const VERSION: u64 = 3;
fn read(s: &mut Stream) -> io::Result<Frame> {
    let mut b = [0; 64];
    s.read_exact(&mut b)?;
    Ok(std::array::from_fn(|i| {
        u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap())
    }))
}
fn write(s: &mut Stream, f: Frame) -> io::Result<()> {
    let mut b = [0; 64];
    for (v, w) in f.iter().zip(b.as_chunks_mut::<8>().0) {
        w.copy_from_slice(&v.to_le_bytes())
    }
    s.write_all(&b)
}
const SIZE: usize = 512;
fn words(m: &[u8]) -> &[AtomicU64; 64] {
    assert_eq!(m.len(), SIZE);
    // Die Abbildung beginnt an einer Seitengrenze. Ausschließlich atomare
    // Zugriffe auf vollständige u64, kein Kürzen oder Ersetzen im Betrieb.
    unsafe { &*m.as_ptr().cast::<[AtomicU64; 64]>() }
}
fn publish(m: &mut MmapMut, cards: &[Card], stamp: u64, book: &ledger::Ledger) {
    let a = words(m);
    a[0].fetch_add(1, SeqCst);
    a[1].store(stamp, SeqCst);
    a[2].store(cards.len() as u64, SeqCst);
    for (c, row) in cards.iter().zip(a[3..].as_chunks::<6>().0) {
        for (p, x) in row.iter().zip([
            c.bus,
            c.total,
            c.free,
            c.load,
            c.display as u64,
            book.pending(c.bus),
        ]) {
            p.store(x, SeqCst);
        }
    }
    a[0].fetch_add(1, SeqCst);
}
pub struct Client {
    stream: Option<Stream>,
    #[cfg(windows)]
    kanal: Option<kanal::Kanal>,
    map: Mmap,
    guard: Option<File>,
    path: PathBuf,
    active: bool,
}
impl Client {
    pub fn connect(dir: &Path) -> io::Result<Self> {
        Self::verbinden(dir, false)
    }
    /// Für die Bilanz und das Lagebild. Keine Sperrdatei und keine Zusagen.
    pub fn beobachten(dir: &Path) -> io::Result<Self> {
        Self::verbinden(dir, true)
    }
    fn verbinden(dir: &Path, lesen: bool) -> io::Result<Self> {
        let name = fs::read_to_string(dir.join("adresse"))?;
        let mut stream = Stream::connect(name.to_ns_name::<GenericNamespaced>()?)?;
        #[cfg(windows)]
        let angebot = if lesen { 0 } else { kanal::KENNUNG };
        #[cfg(not(windows))]
        let angebot = 0;
        write(&mut stream, [0, VERSION, angebot, 0, 0, 0, 0, 0])?;
        let reply = read(&mut stream)?;
        if reply[1] != VERSION {
            return Err(io::Error::other("Protokollversion"));
        }
        #[cfg(windows)]
        let kanal = if lesen {
            None
        } else {
            kanal::client(&mut stream, reply)?
        };
        let file = File::open(dir.join(format!("lage-{}", reply[2])))?;
        if file.metadata()?.len() != SIZE as u64 {
            return Err(io::Error::other("Lagegröße"));
        }
        // Datei mit fester Länge pro Dienstgeneration, nur lesend geöffnet.
        let map = unsafe { Mmap::map(&file)? };
        Ok(Self {
            stream: Some(stream),
            #[cfg(windows)]
            kanal,
            map,
            guard: if lesen {
                None
            } else {
                Some(ledger::acquire(dir, reply[3])?)
            },
            path: dir.join(format!("client-{}", reply[3])),
            active: false,
        })
    }
    /// Zeigt den tatsächlich vereinbarten Transport an.
    #[cfg(windows)]
    pub fn ereigniskanal(&self) -> bool {
        self.kanal.is_some() && self.stream.is_some()
    }
    /// Messzeit, Anzahl, dann je sechs Worte PCI, gesamt, frei, Last, Anzeige, vorgemerkt.
    pub fn snapshot(&self) -> Option<[u64; 63]> {
        let a = words(&self.map);
        for _ in 0..32 {
            let v = a[0].load(SeqCst);
            if v != 0 && v & 1 == 0 {
                let r = std::array::from_fn(|i| a[i + 1].load(SeqCst));
                if a[0].load(SeqCst) == v {
                    return Some(r);
                }
            }
            std::hint::spin_loop()
        }
        None
    }
    fn call(&mut self, frame: Frame) -> io::Result<Frame> {
        if self.guard.is_none() && !lesend(frame[0]) {
            return Err(io::Error::other("Nur lesende Verbindung"));
        }
        let stream = self.stream.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        let before = self.active;
        if frame[0] == 2 {
            self.active = true
        }
        #[cfg(windows)]
        let result = match &mut self.kanal {
            Some(k) => k.ruf(frame),
            None => write(stream, frame).and_then(|_| read(stream)),
        };
        #[cfg(not(windows))]
        let result = write(stream, frame).and_then(|_| read(stream));
        let r = result.inspect_err(|_| {
            self.stream.take();
        })?;
        if frame[0] == 2 {
            self.active = before || r[0] == 0
        }
        if frame[0] == 5 && r[0] == 0 {
            self.active = false
        }
        Ok(r)
    }
    /// Stand seit Dienststart. Keine eigene Treibermessung.
    pub fn bilanz(&mut self, bus: u64) -> io::Result<Frame> {
        let r = self.call([15, bus, 0, 0, 0, 0, 0, 0])?;
        if r[0] != 0 || r[1] != bus {
            return Err(io::Error::other(
                "Karte unbekannt oder Dienst älter als r14",
            ));
        }
        Ok(r)
    }
    pub fn refresh(&mut self) -> io::Result<Frame> {
        self.call([1, 0, 0, 0, 0, 0, 0, 0])
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        if self.guard.is_none() {
            return;
        }
        if self.active {
            std::mem::forget(self.guard.take());
        } else {
            drop(self.guard.take());
            let _ = fs::remove_file(&self.path);
        }
    }
}
impl Client {
    pub fn ram_ready(&mut self, model: u64, mib: u64) -> io::Result<Frame> {
        self.call([8, 0, mib, model, 0, 0, 0, 0])
    }
    pub fn ram_mib(&mut self, model: u64) -> io::Result<u64> {
        Ok(self.call([9, 0, 0, model, 0, 0, 0, 0])?[1])
    }
    pub fn batch(&mut self, job: Job, count: std::num::NonZeroU16) -> io::Result<Frame> {
        let mut f = job.frame();
        f[7] = count.get() as u64;
        self.call(f)
    }
    pub fn finish(&mut self, elapsed: std::time::Duration) -> io::Result<Frame> {
        self.call([
            5,
            0,
            0,
            0,
            0,
            elapsed.as_micros().try_into().unwrap_or(u64::MAX),
            0,
            0,
        ])
    }
    pub fn external(&mut self, job: Job) -> io::Result<Frame> {
        let mut f = job.frame();
        f[7] = 1 << 63;
        self.call(f)
    }
    pub fn request(&mut self, job: Job) -> io::Result<Frame> {
        self.call(job.frame())
    }
    pub fn cancel(&mut self) -> io::Result<Frame> {
        self.call([6, 0, 0, 0, 0, 0, 0, 0])
    }
    pub fn reserve(&mut self, bus: u64, mib: u64, model: u64, headroom: u64) -> io::Result<Frame> {
        self.call([2, bus, mib, model, headroom, 1000, 0, 0])
    }
    pub fn occupied(&mut self) -> io::Result<Frame> {
        self.call([3, 0, 0, 0, 0, 0, 0, 0])
    }
    pub fn resume(&mut self, duration_ms: u64) -> io::Result<Frame> {
        #[cfg(windows)]
        let messen = u64::from(self.ereigniskanal());
        #[cfg(not(windows))]
        let messen = 0;
        self.call([7, 0, 0, 0, 0, duration_ms, 0, messen])
    }
    pub fn warm(&mut self) -> io::Result<Frame> {
        self.call([4, 0, 0, 0, 0, 0, 0, 0])
    }
    pub fn release(&mut self) -> io::Result<Frame> {
        self.call([5, 0, 0, 0, 0, 0, 0, 0])
    }
}
type Answer = mpsc::SyncSender<Frame>;
type Shared = std::sync::Arc<std::sync::Mutex<Core>>;
// Der Pipe-Thread bearbeitet die Nachricht unter exklusivem Zugriff.
// Weder das Warten auf die Pipe noch NVML laufen unter dieser Sperre.
struct Core {
    book: ledger::Ledger,
    map: MmapMut,
    cards: Vec<Card>,
    stamp: u64,
    voraus: bool,
    sampled: Option<std::time::Instant>,
    pending: Vec<(u64, Frame, Answer)>,
    sensor: mpsc::SyncSender<()>,
    failed: bool,
}
impl Core {
    fn dispatch(&mut self, id: u64, f: Frame) -> io::Result<Frame> {
        let r = self.book.dispatch(id, f, &self.cards, self.stamp)?;
        // Warm und resume ändern keines der veröffentlichten Felder.
        if f[0] == 14 {
            self.sampled = None
        }
        if matches!(f[0], 0 | 1 | 3 | 14) || (matches!(f[0], 2 | 5 | 10) && r[0] == 0) {
            publish(&mut self.map, &self.cards, self.stamp, &self.book)
        }
        Ok(r)
    }
    // Nur eine Platzanfrage ohne Prozessanmeldung kann beim Trennen
    // ausschließlich die logische Vormerkung ändern. Messalter beibehalten.
    fn trennen(&mut self, id: u64, nutzung: Nutzung) -> io::Result<()> {
        if self.failed || nutzung == Nutzung::Leser {
            return Ok(());
        }
        if nutzung == Nutzung::Aktiv {
            self.sampled = None;
        }
        self.dispatch(id, [0; 8])?;
        Ok(())
    }
    fn request(&mut self, id: u64, f: Frame, ack: &Answer) -> io::Result<Option<Frame>> {
        if self.failed {
            return Err(io::Error::other("Dienst angehalten"));
        }
        // Am Ende eines Schritts einmal vorziehen. Kein Timer und kein
        // weiterer Treiberaufruf ohne neue Arbeit.
        if matches!(f[0], 4 | 13) {
            let r = self.dispatch(id, f)?;
            if r[0] == 0
                && !self.voraus
                && self.pending.is_empty()
                && self
                    .sampled
                    .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(210))
            {
                self.sensor.try_send(()).map_err(io::Error::other)?;
                self.voraus = true;
            }
            return Ok(Some(r));
        }
        let needs_sensor = matches!(f[0], 1 | 3)
            || (matches!(f[0], 2 | 7 | 10 | 12)
                && !self
                    .sampled
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(250)));
        if !needs_sensor {
            return self.dispatch(id, f).map(Some);
        }
        if self.pending.is_empty() {
            self.book.reap()?;
            if !self.voraus {
                self.sensor.try_send(()).map_err(io::Error::other)?
            }
        }
        self.pending.push((id, f, ack.clone()));
        Ok(None)
    }
    fn measured(
        &mut self,
        stamp: u64,
        start: std::time::Instant,
        cards: Vec<Card>,
    ) -> io::Result<()> {
        if self.failed || cards.len() > 10 {
            return Err(io::Error::other("Ungültige Dienstmessung"));
        }
        // Eine inzwischen angeforderte frische Messung hat ihren eigenen
        // Auftrag. Ein vor dem Abmelden begonnenes Ergebnis ist ungültig.
        if std::mem::take(&mut self.voraus) {
            if !self.pending.is_empty() {
                self.sensor.try_send(()).map_err(io::Error::other)?;
                return Ok(());
            }
            if self.sampled.is_none() {
                return Ok(());
            }
        }
        self.sampled = Some(start);
        self.stamp = stamp;
        self.book.plan.messen(&cards);
        self.cards = cards;
        publish(&mut self.map, &self.cards, self.stamp, &self.book);
        let mut batch = std::mem::take(&mut self.pending);
        for (id, f, ack) in batch.drain(..) {
            let reply = self.dispatch(id, f)?;
            let _ = ack.try_send(reply);
        }
        self.pending = batch;
        Ok(())
    }
}
// Diese Aufrufe hinterlassen weder Platz, Vormerkung noch Warteschlangeneintrag.
// Auch neue Aufrufe werden bis zur expliziten Prüfung vorsichtig abgemeldet.
fn lesend(op: u64) -> bool {
    matches!(op, 1 | 9 | 15 | 16)
}
fn erlaubt(version: u64, op: u64) -> bool {
    matches!((version, op), (3, 1..=9 | 15 | 16) | (4, 10..=13))
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Nutzung {
    Leser,
    NurPlatz,
    Aktiv,
}
impl Nutzung {
    fn mit(self, op: u64) -> Self {
        if lesend(op) || self == Self::Aktiv {
            self
        } else if op == 10 {
            Self::NurPlatz
        } else {
            Self::Aktiv
        }
    }
}
fn peer(mut s: Stream, id: u64, epoch: u64, core: Shared) -> io::Result<()> {
    let h = read(&mut s)?;
    // Protokoll 4 ergänzt 3 und lässt dessen Aufrufe unverändert.
    let version = h[1];
    if h[0] != 0 || !(VERSION..=4).contains(&version) {
        return Ok(());
    }
    #[cfg(windows)]
    if version == VERSION && h[2] == kanal::KENNUNG && kanal::dienst(&mut s, id, epoch, &core)? {
        return Ok(());
    }
    write(&mut s, [0, version, epoch, id, 0, 0, 0, 0])?;
    bedienen(&mut s, id, version, core)
}
trait Transport {
    fn empfang(&mut self) -> io::Result<Frame>;
    fn sende(&mut self, r: Frame) -> io::Result<()>;
}
impl Transport for Stream {
    fn empfang(&mut self) -> io::Result<Frame> {
        read(self)
    }
    fn sende(&mut self, r: Frame) -> io::Result<()> {
        write(self, r)
    }
}
fn bedienen(s: &mut impl Transport, id: u64, version: u64, core: Shared) -> io::Result<()> {
    let (ack, rx) = mpsc::sync_channel(1);
    let mut nutzung = Nutzung::Leser;
    while let Ok(f) = s.empfang() {
        if f[0] == 0 {
            break;
        }
        if !erlaubt(version, f[0]) {
            if s.sende([1, 0, 0, 0, 0, 0, 0, 0]).is_err() {
                break;
            }
            continue;
        }
        let warm = (f[0] == 7 && f[7] == 1).then(std::time::Instant::now);
        nutzung = nutzung.mit(f[0]);
        let result = {
            let mut c = core.lock().map_err(|_| io::Error::other("Planer"))?;
            match c.request(id, f, &ack) {
                Ok(answer) => answer,
                Err(e) => {
                    c.failed = true;
                    let _ = c.sensor.try_send(());
                    return Err(e);
                }
            }
        };
        let mut reply = match result {
            Some(r) => r,
            None => rx.recv().map_err(io::Error::other)?,
        };
        if f[0] == 11 && reply[0] == 0 {
            watch(&core, id);
        }
        if let Some(t) = warm.filter(|_| reply[0] == 0) {
            reply[7] = t.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        }
        if s.sende(reply).is_err() {
            break;
        }
    }
    if nutzung == Nutzung::Leser {
        return Ok(());
    }
    let mut c = core.lock().map_err(|_| io::Error::other("Planer"))?;
    c.trennen(id, nutzung)
}
/// Meldet das Ende eines Modellprozesses als Ereignis, ohne Abfragetakt.
fn watch(core: &Shared, id: u64) {
    let Some(job) = core.lock().ok().and_then(|c| c.book.baum(id)) else {
        return;
    };
    let core = core.clone();
    thread::spawn(move || {
        job.warten();
        let Ok(mut c) = core.lock() else { return };
        if !c.failed && c.dispatch(id, [14, 0, 0, 0, 0, 0, 0, 0]).is_err() {
            c.failed = true;
            let _ = c.sensor.try_send(());
        }
    });
}
/// Warum `serve` nicht in Betrieb ging. Für Projekte, die den Dienst selbst
/// starten und daran entscheiden, ob ein neuer Start sinnvoll ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abbruch {
    /// Eine andere Instanz hält die Sperre. Nichts zu tun.
    LaeuftBereits,
    /// Keine oder mehr als zehn Karten. Ein neuer Start ändert daran nichts.
    KeineKarte,
    /// Datenbestand, Rechte oder Pipe. Erst nach Klärung neu starten.
    Anlauf,
}
#[derive(Debug)]
struct Startfehler(Abbruch, String);
impl std::fmt::Display for Startfehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Startfehler {}
fn startfehler(art: Abbruch) -> impl Fn(io::Error) -> io::Error {
    move |e| io::Error::other(Startfehler(art, e.to_string()))
}
/// Grund eines Fehlers von `serve` vor Betriebsbeginn, `None` danach.
pub fn abbruch(e: &io::Error) -> Option<Abbruch> {
    e.get_ref()?.downcast_ref::<Startfehler>().map(|s| s.0)
}
pub fn serve(dir: PathBuf, sense: impl FnMut() -> Vec<Card>) -> io::Result<()> {
    let anlauf = startfehler(Abbruch::Anlauf);
    fs::create_dir_all(&dir).map_err(&anlauf)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("dienst"))
        .map_err(&anlauf)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            return Err(startfehler(Abbruch::LaeuftBereits)(io::Error::other(
                "GPUSchlopf läuft bereits",
            )))
        }
        Err(fs::TryLockError::Error(e)) => return Err(anlauf(e)),
    }
    betrieb(dir, sense, lock)
}
fn betrieb(dir: PathBuf, mut sense: impl FnMut() -> Vec<Card>, _lock: File) -> io::Result<()> {
    let anlauf = startfehler(Abbruch::Anlauf);
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let name = format!("gpuschlopf-{epoch}");
    let listener = ListenerOptions::new()
        .name(
            name.clone()
                .to_ns_name::<GenericNamespaced>()
                .map_err(&anlauf)?,
        )
        .create_sync()
        .map_err(&anlauf)?;
    for f in fs::read_dir(&dir).map_err(&anlauf)?.flatten() {
        if f.file_name().to_string_lossy().starts_with("lage-") {
            let _ = fs::remove_file(f.path());
        }
    }
    let file = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(dir.join(format!("lage-{epoch}")))
        .map_err(&anlauf)?;
    file.set_len(SIZE as u64).map_err(&anlauf)?;
    // Genau ein Schreiber unter der Instanzsperre, separate Datei je Start.
    let mut map = unsafe { MmapMut::map_mut(&file).map_err(&anlauf)? };
    let mut book = ledger::Ledger::open(&dir).map_err(&anlauf)?;
    book.reap().map_err(&anlauf)?;
    let stamp = now();
    let cards = sense();
    if cards.len() > 10 || cards.is_empty() {
        return Err(startfehler(Abbruch::KeineKarte)(io::Error::other(
            "1 bis 10 Karten erwartet",
        )));
    }

    book.plan.messen(&cards);
    publish(&mut map, &cards, stamp, &book);
    let owners = book.besitzer();
    let (sensor, requests) = mpsc::sync_channel(1);
    let state = std::sync::Arc::new(std::sync::Mutex::new(Core {
        sensor,
        map,
        book,
        cards,
        stamp,
        voraus: false,
        sampled: None,
        pending: Vec::new(),
        failed: false,
    }));
    let shared = state.clone();
    for id in owners {
        watch(&shared, id);
    }
    fs::write(dir.join("adresse"), name).map_err(&anlauf)?;
    thread::spawn(move || {
        for (i, conn) in listener.incoming().enumerate() {
            if let Ok(s) = conn {
                let core = shared.clone();
                thread::spawn(move || {
                    let _ = peer(s, epoch.wrapping_add(i as u64), epoch, core);
                });
            }
        }
    });
    for () in requests {
        let stamp = now();
        let start = std::time::Instant::now();
        let cards = sense();
        let mut core = state.lock().map_err(|_| io::Error::other("Planer"))?;
        if let Err(e) = core.measured(stamp, start, cards) {
            core.failed = true;
            core.pending.clear();
            return Err(e);
        }
    }
    Err(io::Error::other("Planer beendet"))
}
#[test]
fn konsistente_felder() {
    let dir = std::env::temp_dir().join(format!("lage-test-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir).unwrap();
    let mut m = MmapMut::map_anon(SIZE).unwrap();
    publish(
        &mut m,
        &[Card {
            bus: 1,
            free: 4000,
            ..Default::default()
        }],
        123,
        &ledger::Ledger::open(&dir).unwrap(),
    );
    let a = words(&m);
    assert_eq!(a[0].load(SeqCst), 2);
    assert_eq!(a[5].load(SeqCst), 4000);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn sensor_blockiert_keine_buchung() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("core-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let guard = ledger::acquire(&dir, 1)?;
    let (sensor, requests) = mpsc::sync_channel(1);
    let (ack, rx) = mpsc::sync_channel(1);
    let card = Card {
        bus: 1,
        free: 7000,
        total: 8192,
        ..Default::default()
    };
    let mut core = Core {
        sensor,
        book: ledger::Ledger::open(&dir)?,
        map: MmapMut::map_anon(SIZE)?,
        cards: vec![card],
        stamp: now(),
        voraus: false,
        sampled: Some(std::time::Instant::now()),
        pending: Vec::new(),
        failed: false,
    };
    assert_eq!(
        core.request(1, [2, 1, 1000, 1, 2000, 1000, 0, 0], &ack)?
            .unwrap()[0],
        0
    );
    assert!(core.request(2, [1, 0, 0, 0, 0, 0, 0, 0], &ack)?.is_none());
    requests.try_recv().unwrap();
    assert_eq!(
        core.request(1, [5, 0, 0, 0, 0, 0, 0, 0], &ack)?.unwrap()[0],
        0
    );
    assert_eq!(core.book.pending(1), 0);
    core.measured(567, std::time::Instant::now(), vec![card])?;
    assert_eq!(rx.try_recv().unwrap()[1], 567);
    drop(core);
    drop(guard);
    fs::remove_dir_all(dir)
}
#[test]
fn version_begrenzt_aufrufe() {
    for op in 0..=17 {
        assert_eq!(
            erlaubt(3, op),
            (1..=9).contains(&op) || matches!(op, 15 | 16)
        );
        assert_eq!(lesend(op), [1, 9, 15, 16].contains(&op));
        assert_eq!(erlaubt(4, op), (10..=13).contains(&op));
    }
}

#[test]
fn vorabmessung_ersetzt_keine_frische_abfrage() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("voraus-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let guard = ledger::acquire(&dir, 1)?;
    let (sensor, requests) = mpsc::sync_channel(1);
    let (ack, rx) = mpsc::sync_channel(1);
    let card = Card {
        bus: 1,
        free: 7000,
        total: 8192,
        ..Default::default()
    };
    let mut core = Core {
        sensor,
        book: ledger::Ledger::open(&dir)?,
        map: MmapMut::map_anon(SIZE)?,
        cards: vec![card],
        stamp: now(),
        sampled: Some(std::time::Instant::now() - std::time::Duration::from_millis(215)),
        pending: Vec::new(),
        failed: false,
        voraus: false,
    };
    assert_eq!(core.dispatch(1, [2, 1, 1000, 1, 2000, 1000, 0, 0])?[0], 0);
    core.cards[0].free = 6000;
    assert_eq!(core.dispatch(1, [3, 0, 0, 0, 0, 0, 0, 0])?[0], 0);
    assert_eq!(
        core.request(1, [4, 0, 0, 0, 0, 0, 0, 0], &ack)?.unwrap()[0],
        0
    );
    requests.try_recv().unwrap();
    assert!(core.request(2, [1, 0, 0, 0, 0, 0, 0, 0], &ack)?.is_none());
    core.measured(10, std::time::Instant::now(), vec![card])?;
    assert!(rx.try_recv().is_err());
    requests.try_recv().unwrap();
    core.measured(11, std::time::Instant::now(), vec![card])?;
    assert_eq!(rx.try_recv().unwrap()[1], 11);
    assert!(requests.try_recv().is_err());
    drop(core);
    drop(guard);
    fs::remove_dir_all(dir)
}

#[cfg(test)]
mod dauertest;

#[test]
fn reine_platzrueckgabe_behaelt_das_messalter() -> io::Result<()> {
    let dir = std::env::temp_dir().join(format!("platzcache-{}-{}", std::process::id(), now()));
    fs::create_dir(&dir)?;
    let (sensor, requests) = mpsc::sync_channel(1);
    let (ack, _rx) = mpsc::sync_channel(1);
    let zeit = std::time::Instant::now();
    let mut c = Core {
        sensor,
        book: ledger::Ledger::open(&dir)?,
        map: MmapMut::map_anon(SIZE)?,
        cards: vec![Card {
            bus: 1,
            uuid: 9,
            free: 7000,
            total: 8192,
            ..Default::default()
        }],
        stamp: now(),
        voraus: false,
        sampled: Some(zeit),
        pending: Vec::new(),
        failed: false,
    };
    let platz = [10, 0, 1000, 0, 0, 0, 0, 0];
    let art = Nutzung::Leser.mit(10).mit(10);
    assert_eq!(art, Nutzung::NurPlatz);
    assert_eq!(c.dispatch(1, platz)?[0], 0);
    assert_eq!(c.book.pending(1), 1000);
    c.trennen(1, art)?;
    assert_eq!(c.book.pending(1), 0);
    assert_eq!(words(&c.map)[8].load(SeqCst), 0);
    assert_eq!(c.sampled, Some(zeit));
    c.sampled = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
    c.trennen(2, art)?;
    assert!(c.request(3, platz, &ack)?.is_none());
    requests.try_recv().unwrap();
    c.sampled = Some(zeit);
    let aktiv = art.mit(11).mit(10).mit(15);
    assert_eq!(aktiv, Nutzung::Aktiv);
    c.trennen(4, aktiv)?;
    assert!(c.sampled.is_none());
    drop(c);
    fs::remove_dir_all(dir)
}
