//! Zuschaltbares Zeitbudget in Blood (`blood/budget.blood`). Standard bleibt Rust.
//! `GPUSCHLOPF_BLOOD=1` lädt die Bibliothek aus dem Ordner der EXE. Fehlt sie oder
//! meldet sie einen Fehler, rechnet Rust.
use libloading::Library;
use std::{collections::VecDeque, path::Path, sync::OnceLock};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Span {
    pub start: u64,
    pub end: u64,
    pub before: u64,
}
type Zahl = unsafe extern "C" fn() -> u32;
type Frage<R> =
    unsafe extern "C" fn(*const Span, usize, *const Span, usize, u64, u64, u64, u64) -> R;
pub struct Blood {
    fits: Frage<u32>,
    rest: Frage<u64>,
    fehler: Zahl,
    _lib: Library,
}
impl Blood {
    pub fn load(path: &Path) -> Result<Self, String> {
        // SAFETY: Voller Pfad zur eigenen Bibliothek. Die Signaturen entsprechen
        // Version 1 aus budget.blood. `_lib` hält die Funktionszeiger gültig.
        unsafe {
            let lib = Library::new(path).map_err(|e| e.to_string())?;
            macro_rules! sym {
                ($name:literal) => {
                    *lib.get($name).map_err(|e| e.to_string())?
                };
            }
            let version: Zahl = sym!(b"gpuschlopf_budget_version\0");
            if version() != 1 {
                return Err("andere Version der Bibliothek".into());
            }
            Ok(Self {
                fits: sym!(b"gpuschlopf_budget_fits\0"),
                rest: sym!(b"gpuschlopf_budget_rest\0"),
                fehler: sym!(b"blood_last_trap_code\0"),
                _lib: lib,
            })
        }
    }
    /// `None` nach einem Laufzeitfehler in Blood.
    fn ask<R>(&self, f: Frage<R>, h: &VecDeque<Span>, z: [u64; 4]) -> Option<R> {
        let (a, b) = h.as_slices();
        // SAFETY: Beide Stücke leben bis nach dem Aufruf und werden nur gelesen.
        // Der Fehlercode gilt für den letzten Aufruf auf diesem Thread.
        unsafe {
            let r = f(
                a.as_ptr(),
                a.len(),
                b.as_ptr(),
                b.len(),
                z[0],
                z[1],
                z[2],
                z[3],
            );
            ((self.fehler)() == 0).then_some(r)
        }
    }
    pub fn fits(
        &self,
        h: &VecDeque<Span>,
        t: u64,
        d: u64,
        limit: u64,
        window: u64,
    ) -> Option<bool> {
        self.ask(self.fits, h, [t, d, limit, window])
            .map(|v| v == 1)
    }
    pub fn rest(&self, h: &VecDeque<Span>, t: u64, d: u64, limit: u64, window: u64) -> Option<u64> {
        self.ask(self.rest, h, [t, d, limit, window])
    }
}
/// Einmal je Prozess entscheiden und melden.
pub fn active() -> Option<&'static Blood> {
    static BLOOD: OnceLock<Option<Blood>> = OnceLock::new();
    BLOOD
        .get_or_init(|| {
            if std::env::var_os("GPUSCHLOPF_BLOOD").is_none_or(|v| v != "1") {
                return None;
            }
            let name = if cfg!(windows) {
                "gpuschlopf_budget.dll"
            } else {
                "libgpuschlopf_budget.so"
            };
            let geladen = std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| Blood::load(&exe.with_file_name(name)));
            match geladen {
                Ok(b) => {
                    eprintln!("Zeitbudget: Blood");
                    Some(b)
                }
                Err(e) => {
                    eprintln!("Zeitbudget: Rust, Blood nicht geladen ({e})");
                    None
                }
            }
        })
        .as_ref()
}
