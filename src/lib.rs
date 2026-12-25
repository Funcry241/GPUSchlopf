//! Lokale Steuerleitung. Alle Größen in MiB, Zeiten in ms.
mod budget;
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
    stream: Stream,
    map: Mmap,
    guard: Option<File>,
    path: PathBuf,
    active: bool,
}
impl Client {
    pub fn connect(dir: &Path) -> io::Result<Self> {
        let name = fs::read_to_string(dir.join("adresse"))?;
        let mut stream = Stream::connect(name.to_ns_name::<GenericNamespaced>()?)?;
        write(&mut stream, [0, VERSION, 0, 0, 0, 0, 0, 0])?;
        let reply = read(&mut stream)?;
        if reply[1] != VERSION {
            return Err(io::Error::other("Protokollversion"));
        }
        let file = File::open(dir.join(format!("lage-{}", reply[2])))?;
        if file.metadata()?.len() != SIZE as u64 {
            return Err(io::Error::other("Lagegröße"));
        }
        // Datei mit fester Länge pro Dienstgeneration, nur lesend geöffnet.
        let map = unsafe { Mmap::map(&file)? };
        Ok(Self {
            stream,
            map,
            guard: Some(ledger::acquire(dir, reply[3])?),
            path: dir.join(format!("client-{}", reply[3])),
            active: false,
        })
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
        let before = self.active;
        if frame[0] == 2 {
            self.active = true
        }
        write(&mut self.stream, frame)?;
        let r = read(&mut self.stream)?;
        if frame[0] == 2 {
            self.active = before || r[0] == 0
        }
        if frame[0] == 5 && r[0] == 0 {
            self.active = false
        }
        Ok(r)
    }
    pub fn refresh(&mut self) -> io::Result<Frame> {
        self.call([1, 0, 0, 0, 0, 0, 0, 0])
    }
}
impl Drop for Client {
    fn drop(&mut self) {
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
        self.call([7, 0, 0, 0, 0, duration_ms, 0, 0])
    }
    pub fn warm(&mut self) -> io::Result<Frame> {
        self.call([4, 0, 0, 0, 0, 0, 0, 0])
    }
    pub fn release(&mut self) -> io::Result<Frame> {
        self.call([5, 0, 0, 0, 0, 0, 0, 0])
    }
}
type Message = (u64, Frame, mpsc::SyncSender<Frame>);
fn peer(mut s: Stream, id: u64, epoch: u64, tx: mpsc::Sender<Message>) -> io::Result<()> {
    let h = read(&mut s)?;
    // Protokoll 4 ergänzt 3 und lässt dessen Aufrufe unverändert.
    let version = h[1];
    if h[0] != 0 || !(VERSION..=4).contains(&version) {
        return Ok(());
    }
    write(&mut s, [0, version, epoch, id, 0, 0, 0, 0])?;
    let (ack, rx) = mpsc::sync_channel(1);
    while let Ok(f) = read(&mut s) {
        if f[0] == 0 || tx.send((id, f, ack.clone())).is_err() {
            break;
        }
        let Ok(reply) = rx.recv() else { break };
        if write(&mut s, reply).is_err() {
            break;
        }
    }
    let _ = tx.send((id, [0; 8], ack));
    Ok(())
}
/// Meldet das Ende eines Modellprozesses als Ereignis, ohne Abfragetakt.
fn watch(tx: &mpsc::Sender<Message>, id: u64, pid: u32, start: u64) {
    let tx = tx.clone();
    thread::spawn(move || {
        prozess::warten(pid, start);
        let (ack, _) = mpsc::sync_channel(1);
        let _ = tx.send((id, [14, 0, 0, 0, 0, 0, 0, 0], ack));
    });
}
pub fn serve(dir: PathBuf, mut sense: impl FnMut() -> Vec<Card>) -> io::Result<()> {
    fs::create_dir_all(&dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("dienst"))?;
    lock.try_lock().map_err(io::Error::other)?;
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let name = format!("gpuschlopf-{epoch}");
    let listener = ListenerOptions::new()
        .name(name.clone().to_ns_name::<GenericNamespaced>()?)
        .create_sync()?;
    for f in fs::read_dir(&dir)?.flatten() {
        if f.file_name().to_string_lossy().starts_with("lage-") {
            let _ = fs::remove_file(f.path());
        }
    }
    let file = File::options()
        .create_new(true)
        .read(true)
        .write(true)
        .open(dir.join(format!("lage-{epoch}")))?;
    file.set_len(SIZE as u64)?;
    // Genau ein Schreiber unter der Instanzsperre, separate Datei je Start.
    let mut map = unsafe { MmapMut::map_mut(&file)? };
    let mut book = ledger::Ledger::open(&dir)?;
    book.reap()?;
    let stamp = now();
    let cards = sense();
    if cards.len() > 10 || cards.is_empty() {
        return Err(io::Error::other("1 bis 10 Karten erwartet"));
    }

    publish(&mut map, &cards, stamp, &book);
    let (tx, rx) = mpsc::channel::<Message>();
    let (ask, requests) = mpsc::sync_channel(1);
    let wake = tx.clone();
    let ends = tx.clone();
    for (id, pid, start) in book.besitzer() {
        watch(&tx, id, pid, start);
    }
    let (give, data) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut stamp = stamp;
        let mut cards = cards;
        let mut pending = Vec::new();
        let mut sampled = std::time::Instant::now();
        let mut valid = false;
        for (id, f, ack) in rx {
            if id == 0 {
                let Ok((when, measure, started)) = data.recv() else {
                    break;
                };
                stamp = when;
                cards = measure;
                sampled = started;
                if cards.len() > 10 {
                    break;
                }
                valid = true;
            } else {
                let fresh = valid && sampled.elapsed() < std::time::Duration::from_millis(250);
                if matches!(f[0], 1 | 3) || (matches!(f[0], 2 | 10) && !fresh) {
                    if pending.is_empty() && (book.reap().is_err() || ask.send(()).is_err()) {
                        break;
                    }
                    pending.push((id, f, ack));
                    continue;
                }
                if matches!(f[0], 0 | 14) {
                    valid = false
                }
                let Ok(reply) = book.dispatch(id, f, &cards, stamp) else {
                    break;
                };
                if !matches!(f[0], 6 | 8 | 9) {
                    publish(&mut map, &cards, stamp, &book)
                }
                if f[0] == 11 && reply[0] == 0 {
                    watch(&ends, id, f[1] as u32, reply[1]);
                }
                let _ = ack.send(reply);
                continue;
            }
            for (p, q, answer) in pending.drain(..) {
                let Ok(reply) = book.dispatch(p, q, &cards, stamp) else {
                    return;
                };
                publish(&mut map, &cards, stamp, &book);
                let _ = answer.send(reply);
            }
        }
    });
    fs::write(dir.join("adresse"), name)?;
    thread::spawn(move || {
        for (i, conn) in listener.incoming().enumerate() {
            if let Ok(s) = conn {
                let tx = tx.clone();
                thread::spawn(move || {
                    let _ = peer(s, epoch.wrapping_add(i as u64), epoch, tx);
                });
            }
        }
    });
    for () in requests {
        let stamp = now();
        let start = std::time::Instant::now();
        let (ignore, _) = mpsc::sync_channel(1);
        if give.send((stamp, sense(), start)).is_err() || wake.send((0, [0; 8], ignore)).is_err() {
            break;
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
