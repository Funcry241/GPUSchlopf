//! Zugang für Rust-Projekte. Der Dienst selbst ist in Blood geschrieben, siehe blood/.
//! Alle Größen in MiB, Zeiten in ms.
pub mod leitung;
pub mod tentakel;
use interprocess::local_socket::{prelude::*, GenericNamespaced, Stream};
use memmap2::Mmap;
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
fn read(s: &mut impl Read) -> io::Result<Frame> {
    let mut b = [0; 64];
    s.read_exact(&mut b)?;
    Ok(std::array::from_fn(|i| {
        u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap())
    }))
}
fn write(s: &mut impl Write, f: Frame) -> io::Result<()> {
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
/// Rechenauftrag für `Client::request`, `batch` und `external`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub bus: u64,
    pub mib: u64,
    pub model: u64,
    pub headroom: u64,
    pub duration_ms: u64,
    pub interactive: bool,
}
impl Job {
    pub fn frame(self) -> Frame {
        [
            2,
            self.bus,
            self.mib,
            self.model,
            self.headroom,
            self.duration_ms,
            self.interactive as u64,
            0,
        ]
    }
}
/// Sperrdatei des Clients. Der Dienst erkennt daran, ob der Prozess noch lebt.
fn acquire(dir: &Path, id: u64) -> io::Result<File> {
    let f = File::options()
        .create_new(true)
        .write(true)
        .open(dir.join(format!("client-{id}")))?;
    f.try_lock().map_err(io::Error::other)?;
    Ok(f)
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
            guard: Some(acquire(dir, reply[3])?),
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
    /// Zähler für Protokoll 4 seit Start, bei alten Diensten nicht verfügbar.
    pub fn modelldiagnose(&mut self) -> io::Result<Option<Frame>> {
        let r = self.call([16, 0, 0, 0, 0, 0, 0, 0])?;
        Ok((r[0] == 0).then_some(r))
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
