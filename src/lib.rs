//! Lokale Steuerleitung. Alle Größen in MiB, Zeiten in ms.
use interprocess::local_socket::{prelude::*, GenericNamespaced, ListenerOptions, Stream};
use memmap2::{Mmap, MmapMut};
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
}
pub type Frame = [u64; 8];
const VERSION: u64 = 1;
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
fn publish(m: &mut MmapMut, cards: &[Card], stamp: u64) {
    let a = words(m);
    a[0].fetch_add(1, SeqCst);
    a[1].store(stamp, SeqCst);
    a[2].store(cards.len() as u64, SeqCst);
    for (c, row) in cards.iter().zip(a[3..].as_chunks::<6>().0) {
        for (p, x) in row
            .iter()
            .zip([c.bus, c.total, c.free, c.load, c.display as u64, 0])
        {
            p.store(x, SeqCst);
        }
    }
    a[0].fetch_add(1, SeqCst);
}
pub struct Client {
    stream: Stream,
    map: Mmap,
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
        Ok(Self { stream, map })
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
    pub fn call(&mut self, frame: Frame) -> io::Result<Frame> {
        write(&mut self.stream, frame)?;
        read(&mut self.stream)
    }
    pub fn refresh(&mut self) -> io::Result<Frame> {
        self.call([1, 0, 0, 0, 0, 0, 0, 0])
    }
}
type Message = (u64, Frame, mpsc::SyncSender<Frame>);
fn peer(mut s: Stream, id: u64, epoch: u64, tx: mpsc::Sender<Message>) -> io::Result<()> {
    let h = read(&mut s)?;
    if h[..2] != [0, VERSION] {
        return Ok(());
    }
    write(&mut s, [0, VERSION, epoch, 0, 0, 0, 0, 0])?;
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
    let stamp = now();
    let cards = sense();
    if cards.len() > 10 || cards.is_empty() {
        return Err(io::Error::other("1 bis 10 Karten erwartet"));
    }
    publish(&mut map, &cards, stamp);
    let (tx, rx) = mpsc::channel::<Message>();
    let (ask, requests) = mpsc::sync_channel(1);
    let (give, data) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut stamp = stamp;
        let mut cards = cards;
        for (_id, f, ack) in rx {
            if f[0] == 0 {
                continue;
            }
            if f[0] == 1 {
                if ask.send(()).is_err() {
                    break;
                }
                let Ok(pair) = data.recv() else { break };
                (stamp, cards) = pair;
                publish(&mut map, &cards, stamp);
            }
            let _ = ack.send([
                u64::from(f[0] != 1),
                stamp,
                cards.len() as u64,
                0,
                0,
                0,
                0,
                0,
            ]);
        }
    });
    fs::write(dir.join("adresse"), name)?;
    thread::spawn(move || {
        for (i, conn) in listener.incoming().enumerate() {
            if let Ok(s) = conn {
                let tx = tx.clone();
                thread::spawn(move || {
                    let _ = peer(s, i as u64 + 1, epoch, tx);
                });
            }
        }
    });
    for () in requests {
        let stamp = now();
        if give.send((stamp, sense())).is_err() {
            break;
        }
    }
    Err(io::Error::other("Planer beendet"))
}
#[test]
fn konsistente_felder() {
    let mut m = MmapMut::map_anon(SIZE).unwrap();
    publish(
        &mut m,
        &[Card {
            bus: 1,
            free: 4000,
            ..Default::default()
        }],
        123,
    );
    let a = words(&m);
    assert_eq!(a[0].load(SeqCst), 2);
    assert_eq!(a[5].load(SeqCst), 4000);
}
