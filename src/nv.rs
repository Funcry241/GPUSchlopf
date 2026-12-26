//! Kleine, nur lesende NVML-Schnittstelle. Keine Handles außerhalb der Sitzung.
use crate::messwerte::{Card, Memory};
use libloading::Library;
use nvml_wrapper_sys::bindings::{
    nvmlDevice_t as Handle, nvmlMemory_v2_t as Mem, nvmlPciInfo_t as Pci, nvmlUtilization_t as Util,
};
use std::{
    ffi::c_char,
    mem::size_of,
    time::{Duration, Instant},
};

type Simple = unsafe extern "C" fn() -> u32;
type Number = unsafe extern "C" fn(Handle, *mut u32) -> u32;
struct Api {
    init: Simple,
    shutdown: Simple,
    count: unsafe extern "C" fn(*mut u32) -> u32,
    driver: unsafe extern "C" fn(*mut c_char, u32) -> u32,
    device: unsafe extern "C" fn(u32, *mut Handle) -> u32,
    name: unsafe extern "C" fn(Handle, *mut c_char, u32) -> u32,
    uuid: Option<unsafe extern "C" fn(Handle, *mut c_char, u32) -> u32>,
    pci: unsafe extern "C" fn(Handle, *mut Pci) -> u32,
    memory: Option<unsafe extern "C" fn(Handle, *mut Mem) -> u32>,
    load: Option<unsafe extern "C" fn(Handle, *mut Util) -> u32>,
    temp: Option<unsafe extern "C" fn(Handle, u32, *mut u32) -> u32>,
    power: Option<Number>,
    display: Option<Number>,
    gen: Option<Number>,
    width: Option<Number>,
    max_gen: Option<Number>,
    max_width: Option<Number>,
    _lib: Library,
}
impl Api {
    fn load() -> Result<Self, String> {
        #[cfg(windows)]
        let path = crate::win::library()?;
        #[cfg(not(windows))]
        let path = "libnvidia-ml.so.1";
        // SAFETY: ABI aus nvml.h (nvml-wrapper-sys 0.9). Die Bibliothek
        // bleibt für alle kopierten Funktionszeiger bis nach shutdown geladen.
        unsafe {
            let lib = Library::new(path).map_err(|e| e.to_string())?;
            macro_rules! sym {
                ($name:literal) => {
                    *lib.get(concat!($name, "\0").as_bytes())
                        .map_err(|e| e.to_string())?
                };
            }
            macro_rules! optional {
                ($name:literal) => {
                    lib.get(concat!($name, "\0").as_bytes()).ok().map(|s| *s)
                };
            }
            Ok(Self {
                init: sym!("nvmlInit_v2"),
                shutdown: sym!("nvmlShutdown"),
                count: sym!("nvmlDeviceGetCount_v2"),
                driver: sym!("nvmlSystemGetDriverVersion"),
                device: sym!("nvmlDeviceGetHandleByIndex_v2"),
                name: sym!("nvmlDeviceGetName"),
                uuid: optional!("nvmlDeviceGetUUID"),
                pci: sym!("nvmlDeviceGetPciInfo_v3"),
                memory: optional!("nvmlDeviceGetMemoryInfo_v2"),
                load: optional!("nvmlDeviceGetUtilizationRates"),
                temp: optional!("nvmlDeviceGetTemperature"),
                power: optional!("nvmlDeviceGetPowerUsage"),
                display: optional!("nvmlDeviceGetDisplayActive"),
                gen: optional!("nvmlDeviceGetCurrPcieLinkGeneration"),
                width: optional!("nvmlDeviceGetCurrPcieLinkWidth"),
                max_gen: optional!("nvmlDeviceGetMaxPcieLinkGeneration"),
                max_width: optional!("nvmlDeviceGetMaxPcieLinkWidth"),
                _lib: lib,
            })
        }
    }
}
fn string(s: &[c_char]) -> String {
    String::from_utf8_lossy(
        &s.iter()
            .take_while(|&&v| v != 0)
            .map(|&v| v as u8)
            .collect::<Vec<_>>(),
    )
    .into_owned()
}
/// `GPU-` und 32 Hexziffern. Andere Formen gelten als unbekannt.
fn uuid(text: &str) -> u128 {
    let hex = text.strip_prefix("GPU-").unwrap_or("").replace('-', "");
    if hex.len() == 32 {
        u128::from_str_radix(&hex, 16).unwrap_or(0)
    } else {
        0
    }
}
#[test]
fn geraetekennung() {
    let id = "GPU-12345678-1234-1234-1234-123456789abc";
    assert_eq!(uuid(id), 0x12345678_1234_1234_1234_123456789abc);
    assert_eq!(uuid("MIG-1"), 0);
}
fn check(code: u32, what: &str) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("{what}: NVML-Fehler {code}"))
    }
}
struct Gpu {
    handle: Handle,
    card: Card,
    max: (Option<u32>, Option<u32>),
    link: (Option<u32>, Option<u32>),
    first: Option<Duration>,
}
pub struct Session {
    api: Api,
    driver: String,
    cards: Vec<Gpu>,
    errors: Vec<String>,
    pub loading: Duration,
    pub init: Duration,
}
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: Session entsteht ausschließlich nach erfolgreichem Init.
        unsafe {
            (self.api.shutdown)();
        }
    }
}
fn number(f: Option<Number>, h: Handle) -> Option<u32> {
    let mut x = 0;
    // SAFETY: nur mit Handles der laufenden Sitzung und gültigem Ausgabepuffer.
    (unsafe { f?(h, &mut x) } == 0).then_some(x)
}
impl Session {
    pub fn open() -> Result<Self, String> {
        let t = Instant::now();
        let api = Api::load()?;
        let loading = t.elapsed();
        let t = Instant::now();
        // SAFETY: Jede Ausgabe ist initialisiert und passend dimensioniert.
        unsafe {
            check((api.init)(), "Initialisierung")?;
            let mut s = Self {
                api,
                driver: String::new(),
                cards: Vec::new(),
                errors: Vec::new(),
                loading,
                init: t.elapsed(),
            };
            let mut count = 0;
            check((s.api.count)(&mut count), "Gerätezahl")?;
            if count == 0 {
                return Err("Keine NVIDIA-Geräte".into());
            }
            let mut driver = [0; 96];
            s.driver = if (s.api.driver)(driver.as_mut_ptr(), 96) == 0 {
                string(&driver)
            } else {
                "–".into()
            };
            for i in 0..count {
                match s.identify(i) {
                    Ok(g) => s.cards.push(g),
                    Err(e) => s.errors.push(format!("GPU {i}: {e}")),
                }
            }
            Ok(s)
        }
    }
    fn identify(&self, i: u32) -> Result<Gpu, String> {
        let a = &self.api;
        let mut h = std::ptr::null_mut();
        let mut name = [0; 96];
        // SAFETY: Pci enthält ausschließlich ganzzahlige Felder. Für die
        // Geräteabfragen wird nur das erfolgreich erhaltene Handle verwendet.
        unsafe {
            let mut pci: Pci = std::mem::zeroed();
            check((a.device)(i, &mut h), "Gerätezugriff")?;
            if h.is_null() {
                return Err("Leeres Gerätehandle".into());
            }
            check((a.name)(h, name.as_mut_ptr(), 96), "Name")?;
            check((a.pci)(h, &mut pci), "PCI")?;
            Ok(Gpu {
                handle: h,
                card: Card {
                    name: string(&name),
                    bus: string(&pci.busId),
                    memory: None,
                    load: None,
                    temp: None,
                    power: None,
                },
                max: (number(a.max_gen, h), number(a.max_width, h)),
                link: (None, None),
                first: None,
            })
        }
    }
    pub fn refresh(&mut self) {
        self.sample(true);
    }
    fn sample(&mut self, diagnostics: bool) {
        let a = &self.api;
        for g in &mut self.cards {
            let start = (diagnostics && g.first.is_none()).then(Instant::now);
            let h = g.handle;
            let c = &mut g.card;
            // SAFETY: Handles werden nicht über Shutdown hinaus verwendet.
            // Mem und Util sind reine C-Zahlenstrukturen mit gültiger Nullbelegung.
            unsafe {
                c.memory = a.memory.and_then(|f| {
                    let mut m: Mem = std::mem::zeroed();
                    m.version = (2 << 24) | size_of::<Mem>() as u32;
                    (f(h, &mut m) == 0).then_some(Memory {
                        total: m.total,
                        used: m.used,
                        free: m.free,
                    })
                });
                c.load = a.load.and_then(|f| {
                    let mut u: Util = std::mem::zeroed();
                    (f(h, &mut u) == 0).then_some(u.gpu)
                });
                c.temp = a.temp.and_then(|f| {
                    let mut t = 0;
                    (f(h, 0, &mut t) == 0).then_some(t)
                });
            }
            if diagnostics {
                c.power = number(a.power, h);
                g.link = (number(a.gen, h), number(a.width, h));
            }
            if let Some(t) = start {
                g.first = Some(t.elapsed());
            }
        }
    }
    pub fn free(&self, bus: &str) -> Option<u64> {
        Some(
            self.cards
                .iter()
                .find(|g| g.card.bus == bus)?
                .card
                .memory
                .as_ref()?
                .free
                >> 20,
        )
    }
    pub fn complete(&self) -> bool {
        self.errors.is_empty()
            && !self.cards.is_empty()
            && self.cards.iter().all(|g| g.card.memory.is_some())
    }
    pub fn render(&self, out: &mut String, first: bool) {
        use std::fmt::Write;
        for e in &self.errors {
            writeln!(out, "{e}").unwrap();
        }
        for g in &self.cards {
            writeln!(out, "{} · Treiber {}", g.card, self.driver).unwrap();
            for (name, (generation, width)) in [("  PCIe aktuell", g.link), (" | Maximum", g.max)] {
                write!(out, "{name} ").unwrap();
                match (generation, width) {
                    (Some(n), Some(w)) => write!(out, "Gen{n} x{w}").unwrap(),
                    _ => out.push('–'),
                }
            }
            if first {
                write!(out, " | erstes Lesen {:.3?}", g.first.unwrap_or_default()).unwrap();
            }
            out.push('\n');
        }
    }
}
impl Session {
    pub fn sensors(&mut self) -> Vec<gpuschlopf::Card> {
        // Leistung und PCIe-Link dienen nur der ausführlichen Diagnose.
        self.sample(false);
        self.cards
            .iter()
            .map(|g| {
                let c = &g.card;
                // SAFETY: Das Handle gehört zur offenen Sitzung. Pci besteht aus
                // Ganzzahlen, der UUID-Puffer hat die an NVML übergebene Größe.
                let (bus, uuid) = unsafe {
                    let mut pci: Pci = std::mem::zeroed();
                    let mut id = [0; 96];
                    let bus = if (self.api.pci)(g.handle, &mut pci) == 0 {
                        u64::from_str_radix(&string(&pci.busId).replace([':', '.'], ""), 16)
                            .unwrap_or_default()
                    } else {
                        0
                    };
                    let identity = match self.api.uuid {
                        Some(f) if f(g.handle, id.as_mut_ptr(), 96) == 0 => uuid(&string(&id)),
                        _ => 0,
                    };
                    (bus, identity)
                };
                gpuschlopf::Card {
                    bus,
                    free: c.memory.as_ref().map_or(0, |m| m.free >> 20),
                    total: c.memory.as_ref().map_or(0, |m| m.total >> 20),
                    load: c.load.unwrap_or(101) as u64,
                    temp: c.temp,
                    display: number(self.api.display, g.handle) != Some(0),
                    uuid,
                }
            })
            .collect()
    }
}
