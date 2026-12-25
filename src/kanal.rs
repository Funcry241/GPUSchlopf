//! Ein Windows-Kanal pro belegender Verbindung, genau eine offene Anfrage.
//! Die Pipe bleibt als unabhängige Abbruchmeldung offen. Sie trägt nach der
//! Bestätigung keine Aufträge mehr. Kein erneutes Senden bei unklarer Antwort.
use super::*;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{
    atomic::{
        AtomicBool,
        Ordering::{AcqRel, Acquire, Relaxed, Release},
    },
    Arc,
};
use windows::{
    core::{GUID, HSTRING},
    Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::{
            Memory::{
                CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
                FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
            },
            Threading::{
                CreateEventW, OpenEventW, SetEvent, SignalObjectAndWait, WaitForSingleObject,
                EVENT_MODIFY_STATE, INFINITE, SYNCHRONIZATION_SYNCHRONIZE,
            },
        },
    },
};
pub(super) const KENNUNG: u64 = 0x475055180002;
// Das letzte Wort entscheidet, wer zuerst da war. Ein Signal wird genau
// dann erzeugt, wenn der Client wirklich auf das Ereignis wartet.
const FRAGE: u64 = 0;
const WARTET: u64 = 1;
const FERTIG: u64 = 2;
const SIZE_MAP: usize = 10 * 8;

struct Sicht(MEMORY_MAPPED_VIEW_ADDRESS);
// SAFETY: Die Sicht ist prozessweit gültig. Ausschließlich ausgerichtete
// Atomics werden verwendet. Erst der letzte Besitzer hebt die Abbildung auf.
unsafe impl Send for Sicht {}
// SAFETY: Kein nicht-atomarer Zugriff auf die gemeinsam genutzten Worte.
unsafe impl Sync for Sicht {}
impl Drop for Sicht {
    fn drop(&mut self) {
        // SAFETY: Genau dieser Aufruf gibt die erfolgreiche Abbildung frei.
        unsafe {
            let _ = UnmapViewOfFile(self.0);
        }
    }
}
impl Sicht {
    fn worte(&self) -> &[AtomicU64; 10] {
        // SAFETY: MapViewOfFile liefert seitenausgerichtete SIZE_MAP Bytes.
        // Die Lebenszeit der Referenz ist auf die Sicht beschränkt.
        unsafe { &*self.0.Value.cast::<[AtomicU64; 10]>() }
    }
}
struct Objekte {
    _speicher: OwnedHandle,
    sicht: Sicht,
    frage: OwnedHandle,
    antwort: OwnedHandle,
    ende: AtomicBool,
}
fn griff(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}
fn fehler(e: windows::core::Error) -> io::Error {
    io::Error::other(e.to_string())
}
fn warte(w: windows::Win32::Foundation::WAIT_EVENT) -> io::Result<()> {
    match w {
        WAIT_OBJECT_0 => Ok(()),
        WAIT_TIMEOUT => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Dienst antwortet nicht",
        )),
        _ => Err(io::Error::last_os_error()),
    }
}
impl Objekte {
    fn verbinden(name: u128, neu: bool) -> io::Result<Self> {
        let titel = |art: &str| HSTRING::from(format!(r"Local\GPUSchlopf-{name:032x}-{art}"));
        let speicher = titel("Daten");
        // SAFETY: Keine vererbbaren Griffe. Neue Objekte haben je Verbindung
        // eine eigene GUID. Nur anonyme, vom System verwaltete Speicherseiten.
        let (datei, sicht) = unsafe {
            let h = if neu {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    None,
                    PAGE_READWRITE,
                    0,
                    SIZE_MAP as u32,
                    &speicher,
                )
            } else {
                OpenFileMappingW(FILE_MAP_WRITE.0, false, &speicher)
            }
            .map_err(fehler)?;
            let datei = OwnedHandle::from_raw_handle(h.0);
            let v = MapViewOfFile(h, FILE_MAP_WRITE, 0, 0, SIZE_MAP);
            if v.Value.is_null() {
                return Err(io::Error::last_os_error());
            }
            (datei, Sicht(v))
        };
        let ereignis = |art: &str| -> io::Result<OwnedHandle> {
            let n = titel(art);
            // SAFETY: Jeweils eigener Griff. Auto-Reset erhält auch ein Signal,
            // das unmittelbar vor Beginn des Wartens eintrifft.
            unsafe {
                let h = if neu {
                    CreateEventW(None, false, false, &n)
                } else {
                    OpenEventW(EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE, false, &n)
                }
                .map_err(fehler)?;
                Ok(OwnedHandle::from_raw_handle(h.0))
            }
        };
        Ok(Self {
            _speicher: datei,
            sicht,
            frage: ereignis("Frage")?,
            antwort: ereignis("Antwort")?,
            ende: AtomicBool::new(false),
        })
    }
    fn stop(&self) {
        self.ende.store(true, Release);
        // SAFETY: Der eigene Ereignisgriff lebt bis nach dem Wecken.
        unsafe {
            let _ = SetEvent(griff(&self.frage));
        }
    }
}
pub(super) struct Kanal {
    obj: Arc<Objekte>,
    folge: u64,
}
impl Kanal {
    fn senden(&mut self, f: Frame) {
        let w = self.obj.sicht.worte();
        for (wort, x) in w[1..9].iter().zip(f) {
            wort.store(x, Relaxed);
        }
        self.folge = self.folge.wrapping_add(1);
        w[0].store(self.folge, Release);
    }
    fn holen(&mut self) -> io::Result<Frame> {
        let w = self.obj.sicht.worte();
        self.folge = self.folge.wrapping_add(1);
        if w[0].load(Acquire) != self.folge {
            return Err(io::Error::other("Falsche Antwortfolge"));
        }
        Ok(std::array::from_fn(|i| w[i + 1].load(Relaxed)))
    }
    pub fn ruf(&mut self, f: Frame) -> io::Result<Frame> {
        // Nur kurze Buchungen. Beim Wiederaufnehmen nach einer Pause
        // kann das Aufwecken des Dienstthreads etwas länger dauern.
        let kurz = matches!(f[0], 2 | 4 | 5 | 7);
        self.obj.sicht.worte()[9].store(if kurz { FRAGE } else { WARTET }, Relaxed);
        self.senden(f);
        let frage = griff(&self.obj.frage);
        let antwort = griff(&self.obj.antwort);
        if kurz {
            let grenze = std::time::Duration::from_micros(if f[0] == 7 { 50 } else { 25 });
            let start = std::time::Instant::now();
            // SAFETY: Der eigene Griff ist bis nach dem Aufruf gültig.
            unsafe { SetEvent(frage) }.map_err(fehler)?;
            let status = &self.obj.sicht.worte()[9];
            while status.load(Acquire) == FRAGE && start.elapsed() < grenze {
                std::hint::spin_loop();
            }
            match status.compare_exchange(FRAGE, WARTET, AcqRel, Acquire) {
                Ok(_) => {
                    // SAFETY: Der Antwortgriff lebt bis nach dem Warten.
                    warte(unsafe { WaitForSingleObject(antwort, 3000) })?;
                }
                Err(FERTIG) => {}
                Err(_) => return Err(io::Error::other("Ungültiger Kanalzustand")),
            }
        } else {
            // SAFETY: Beide Auto-Reset-Ereignisse sind gültig und verschieden.
            warte(unsafe { SignalObjectAndWait(frage, antwort, 3000, false) })?;
        }
        self.holen()
    }
}
impl Transport for Kanal {
    fn empfang(&mut self) -> io::Result<Frame> {
        // SAFETY: Die Pipe weckt bei Abbruch. Kein Zeitgeber im Leerlauf.
        warte(unsafe { WaitForSingleObject(griff(&self.obj.frage), INFINITE) })?;
        if self.obj.ende.load(Acquire) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.holen()
    }
    fn sende(&mut self, r: Frame) -> io::Result<()> {
        self.senden(r);
        match self.obj.sicht.worte()[9].swap(FERTIG, AcqRel) {
            FRAGE => Ok(()),
            WARTET => {
                // SAFETY: Der Kanal hält den Griff bis zum Ende dieses Aufrufs.
                unsafe { SetEvent(griff(&self.obj.antwort)) }.map_err(fehler)
            }
            _ => Err(io::Error::other("Ungültiger Antwortzustand")),
        }
    }
}
pub fn client(s: &mut Stream, reply: Frame) -> io::Result<Option<Kanal>> {
    if reply[4] != KENNUNG {
        return Ok(None);
    }
    let name = (u128::from(reply[5]) << 64) | u128::from(reply[6]);
    let obj = Objekte::verbinden(name, false).ok();
    let wahl = if obj.is_some() { KENNUNG } else { 0 };
    write(s, [wahl, 0, 0, 0, 0, 0, 0, 0])?;
    match read(s)?[0] {
        0 => Ok(None),
        KENNUNG if wahl == KENNUNG => Ok(obj.map(|v| Kanal {
            obj: Arc::new(v),
            folge: 0,
        })),
        _ => Err(io::Error::other("Kanal nicht bestätigt")),
    }
}
pub fn dienst(s: &mut Stream, id: u64, epoch: u64, core: &Shared) -> io::Result<bool> {
    let Ok(guid) = GUID::new() else {
        return Ok(false);
    };
    let name = guid.to_u128();
    let Ok(v) = Objekte::verbinden(name, true) else {
        return Ok(false);
    };
    write(
        s,
        [
            0,
            VERSION,
            epoch,
            id,
            KENNUNG,
            (name >> 64) as u64,
            name as u64,
            0,
        ],
    )?;
    let obj = Arc::new(v);
    if read(s)?[0] == KENNUNG {
        let mut kanal = Kanal {
            obj: obj.clone(),
            folge: 0,
        };
        let kern = core.clone();
        if thread::Builder::new()
            .spawn(move || {
                let _ = bedienen(&mut kanal, id, VERSION, kern);
            })
            .is_ok()
        {
            let result = write(s, [KENNUNG, 0, 0, 0, 0, 0, 0, 0]);
            if result.is_ok() {
                let _ = read(s);
            }
            obj.stop();
            result?;
            return Ok(true);
        }
    }
    write(s, [0; 8])?;
    bedienen(s, id, VERSION, core.clone())?;
    Ok(true)
}

#[test]
fn folge_antwort_und_abbruch() -> io::Result<()> {
    let n = GUID::new().map_err(fehler)?.to_u128();
    let obj = Arc::new(Objekte::verbinden(n, true)?);
    let mut server = Kanal {
        obj: obj.clone(),
        folge: 0,
    };
    let mut client = Kanal {
        obj: Arc::new(Objekte::verbinden(n, false)?),
        folge: 0,
    };
    let arbeit = thread::spawn(move || -> io::Result<()> {
        for i in 1..=2000 {
            let op = if i % 3 == 0 { 1 } else { 7 };
            let mut f = [i; 8];
            f[0] = op;
            assert_eq!(server.empfang()?, f);
            if i % 199 == 0 {
                thread::sleep(std::time::Duration::from_millis(1));
            }
            server.sende([i + 1; 8])?;
        }
        assert_eq!(
            server.empfang().unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        Ok(())
    });
    for i in 1..=2000 {
        let mut f = [i; 8];
        f[0] = if i % 3 == 0 { 1 } else { 7 };
        assert_eq!(client.ruf(f)?, [i + 1; 8]);
    }
    obj.stop();
    arbeit.join().unwrap()?;
    assert!(client.holen().is_err());
    Ok(())
}
