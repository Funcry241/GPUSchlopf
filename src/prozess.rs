//! Lebt der Prozess noch, der den Speicher belegt? PID und Startzeit gemeinsam
//! sind eindeutig, eine PID allein vergibt das Betriebssystem neu.
use std::io;

/// Startzeit eines laufenden Prozesses, `None` nach seinem Ende.
#[cfg(not(windows))]
pub fn start(pid: u32) -> io::Result<Option<u64>> {
    let text = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        t => t?,
    };
    let mut felder = text
        .rsplit_once(')')
        .ok_or_else(|| io::Error::other("Prozessstand"))?
        .1
        .split_whitespace();
    if matches!(felder.next(), Some("Z" | "X")) {
        return Ok(None);
    }
    felder
        .nth(18)
        .and_then(|s| s.parse().ok())
        .map(Some)
        .ok_or_else(|| io::Error::other("Prozessstart"))
}
#[cfg(not(windows))]
pub fn warten(pid: u32, seit: u64) {
    // Nur für Tests. Der Dienst läuft auf Windows und wartet dort ohne Takt.
    while lebt(pid, seit) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
#[cfg(windows)]
mod win {
    use super::io;
    use windows::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, WAIT_OBJECT_0},
        System::Threading::{
            GetProcessTimes, OpenProcess, WaitForSingleObject, INFINITE,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        },
    };
    struct Griff(HANDLE);
    impl Drop for Griff {
        fn drop(&mut self) {
            // SAFETY: eigener, genau einmal geschlossener Griff.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
    fn oeffnen(pid: u32) -> io::Result<Option<(Griff, u64)>> {
        // SAFETY: nur lesende Rechte, alle Ausgaben sind gültige lokale Puffer.
        unsafe {
            let rechte = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
            let g = match OpenProcess(rechte, false, pid) {
                Ok(h) => Griff(h),
                Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(None),
                Err(e) => return Err(io::Error::other(e)),
            };
            if WaitForSingleObject(g.0, 0) == WAIT_OBJECT_0 {
                return Ok(None);
            }
            let mut t = [FILETIME::default(); 4];
            let [a, b, c, d] = &mut t;
            GetProcessTimes(g.0, a, b, c, d).map_err(io::Error::other)?;
            let start = u64::from(t[0].dwHighDateTime) << 32 | u64::from(t[0].dwLowDateTime);
            Ok(Some((g, start)))
        }
    }
    pub fn start(pid: u32) -> io::Result<Option<u64>> {
        Ok(oeffnen(pid)?.map(|p| p.1))
    }
    pub fn warten(pid: u32, seit: u64) {
        if let Ok(Some((g, start))) = oeffnen(pid) {
            if start == seit {
                // SAFETY: Der Griff lebt bis nach dem Warten.
                unsafe { WaitForSingleObject(g.0, INFINITE) };
            }
        }
    }
}
#[cfg(windows)]
pub use win::{start, warten};

/// Im Zweifel lebt er. Ohne Nachweis wird nichts freigegeben.
pub fn lebt(pid: u32, seit: u64) -> bool {
    match start(pid) {
        Ok(s) => s == Some(seit),
        Err(_) => true,
    }
}
