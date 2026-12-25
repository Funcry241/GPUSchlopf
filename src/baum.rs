//! Ein Job je gemeldetem Windows-Modellserver. Kein Beenden fremder Prozesse.
use std::io;

#[cfg(not(windows))]
pub struct Baum(u32, u64);
#[cfg(not(windows))]
impl Baum {
    pub fn neu(pid: u32, start: u64) -> io::Result<Self> {
        Ok(Self(pid, start))
    }
    pub fn wieder(pid: u32, start: u64) -> io::Result<Self> {
        Self::neu(pid, start)
    }
    pub fn leer(&self) -> bool {
        !crate::prozess::lebt(self.0, self.1)
    }
    pub fn warten(&self) {
        crate::prozess::warten(self.0, self.1)
    }
}

#[cfg(windows)]
pub use win::Baum;

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::{
        core::{BOOL, HSTRING},
        Win32::{
            Foundation::{
                DuplicateHandle, DUPLICATE_HANDLE_OPTIONS, ERROR_INVALID_PARAMETER,
                ERROR_NO_MORE_FILES, HANDLE, WAIT_OBJECT_0,
            },
            System::{
                Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                    TH32CS_SNAPPROCESS,
                },
                JobObjects::*,
                Threading::{
                    GetCurrentProcess, OpenProcess, WaitForSingleObject, INFINITE,
                    PROCESS_DUP_HANDLE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
                    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
                },
            },
        },
    };

    pub struct Baum(OwnedHandle);
    fn fehler(e: windows::core::Error) -> io::Error {
        io::Error::other(e.to_string())
    }
    fn name(pid: u32, start: u64) -> HSTRING {
        HSTRING::from(format!(r"Local\GPUSchlopf-{pid}-{start}"))
    }
    fn prozess(pid: u32, zuordnen: bool) -> io::Result<Option<OwnedHandle>> {
        let mut rechte = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        if zuordnen {
            rechte |= PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_DUP_HANDLE
        }
        // SAFETY: OpenProcess liefert bei Erfolg einen eigenen, nicht vererbbaren Griff.
        unsafe {
            match OpenProcess(rechte, false, pid) {
                Ok(h) => Ok(Some(OwnedHandle::from_raw_handle(h.0))),
                Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => Ok(None),
                Err(e) => Err(fehler(e)),
            }
        }
    }
    impl Baum {
        fn handle(&self) -> HANDLE {
            HANDLE(self.0.as_raw_handle())
        }
        fn enthaelt(&self, p: &OwnedHandle) -> io::Result<bool> {
            let mut ja = BOOL::default();
            // SAFETY: Beide Griffe leben bis zum Aufrufende, die Ausgabe ist beschreibbar.
            unsafe { IsProcessInJob(HANDLE(p.as_raw_handle()), Some(self.handle()), &mut ja) }
                .map_err(fehler)?;
            Ok(ja.as_bool())
        }
        pub fn neu(pid: u32, start: u64) -> io::Result<Self> {
            let server = prozess(pid, true)?.ok_or_else(|| io::Error::other("Server beendet"))?;
            if crate::prozess::start(pid)? != Some(start) {
                return Err(io::Error::other("Prozesswechsel"));
            }
            // SAFETY: Kein Abbruchlimit, keine vererbbaren Griffe. Die Zuweisung gilt
            // vor dem ersten Rechenauftrag. Der Servergriff verhindert PID-Verwechslung.
            let job = unsafe {
                let j = CreateJobObjectW(None, &name(pid, start)).map_err(fehler)?;
                let job = Self(OwnedHandle::from_raw_handle(j.0));
                if !job.enthaelt(&server)? {
                    AssignProcessToJobObject(j, HANDLE(server.as_raw_handle())).map_err(fehler)?
                }
                job
            };
            job.kinder_pruefen(pid, start)?;
            // SAFETY: Der Modellserver hält nur JOB_OBJECT_QUERY über einen Dienstneustart.
            // Windows schließt diesen nicht vererbbaren Griff beim Serverende.
            let mut query = HANDLE::default();
            unsafe {
                DuplicateHandle(
                    GetCurrentProcess(),
                    job.handle(),
                    HANDLE(server.as_raw_handle()),
                    &mut query,
                    4,
                    false,
                    DUPLICATE_HANDLE_OPTIONS(0),
                )
            }
            .map_err(fehler)?;
            if crate::prozess::start(pid)? != Some(start) {
                return Err(io::Error::other("Server beendet"));
            }
            Ok(job)
        }
        // Vor der Zuordnung gestartete Kinder erben den Job nicht rückwirkend.
        // Kein Rechnen erlauben, falls ein lebendes Kind außerhalb liegt.
        // Windows vergibt PIDs neu: Ein Prozess, der vor dem Server entstand,
        // trägt nur die alte Eltern-PID eines beendeten Prozesses und ist kein Kind.
        fn kinder_pruefen(&self, pid: u32, seit: u64) -> io::Result<()> {
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            // SAFETY: Ein eigener Snapshot und die passend initialisierte Win32-Struktur.
            unsafe {
                let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(fehler)?;
                let _snapshot = OwnedHandle::from_raw_handle(h.0);
                Process32FirstW(h, &mut entry).map_err(fehler)?;
                loop {
                    if entry.th32ParentProcessID == pid {
                        if let Some(child) = prozess(entry.th32ProcessID, false)? {
                            // Ohne lesbare Startzeit gilt er vorsichtig als Kind.
                            let jung = match crate::prozess::start(entry.th32ProcessID) {
                                Ok(Some(t)) => t >= seit,
                                Ok(None) => false,
                                Err(_) => true,
                            };
                            if jung && !self.enthaelt(&child)? {
                                return Err(io::Error::other("Kind außerhalb des Jobs"));
                            }
                        }
                    }
                    match Process32NextW(h, &mut entry) {
                        Ok(()) => {}
                        Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
                        Err(e) => return Err(fehler(e)),
                    }
                }
            }
            Ok(())
        }
        pub fn wieder(pid: u32, start: u64) -> io::Result<Self> {
            // SAFETY: JOB_OBJECT_QUERY. Ein fehlender Griff ist kein Leerbeleg.
            let h = unsafe { OpenJobObjectW(0x0004, false, &name(pid, start)) }.map_err(fehler)?;
            Ok(Self(unsafe { OwnedHandle::from_raw_handle(h.0) }))
        }
        pub fn leer(&self) -> bool {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: Klasse, Ausgabepuffer und Größe stimmen überein.
            let ok = unsafe {
                QueryInformationJobObject(
                    Some(self.handle()),
                    JobObjectBasicAccountingInformation,
                    std::ptr::from_mut(&mut info).cast(),
                    std::mem::size_of_val(&info) as u32,
                    None,
                )
            };
            ok.is_ok() && info.ActiveProcesses == 0
        }
        fn mitglied(&self) -> io::Result<Option<OwnedHandle>> {
            // Windows x64: zwei DWORD Zähler gefolgt von ULONG_PTR-PIDs.
            let mut data = vec![0usize; 17];
            loop {
                let bytes = std::mem::size_of_val(data.as_slice()) as u32;
                // SAFETY: Zeigerbreit ausgerichteter Puffer. Nur die gemeldeten Einträge lesen.
                let r = unsafe {
                    QueryInformationJobObject(
                        Some(self.handle()),
                        JobObjectBasicProcessIdList,
                        data.as_mut_ptr().cast(),
                        bytes,
                        None,
                    )
                };
                if let Err(e) = r {
                    if e.code() == windows::Win32::Foundation::ERROR_MORE_DATA.to_hresult()
                        && data.len() < 65536
                    {
                        data.resize(data.len() * 2, 0);
                        continue;
                    }
                    return Err(fehler(e));
                }
                let count = data[0] >> 32;
                for &pid in data.iter().skip(1).take(count) {
                    if let Some(p) = prozess(pid as u32, false)? {
                        // SAFETY: Nur auf den eigenen gültigen Prozessgriff prüfen.
                        if self.enthaelt(&p)?
                            && unsafe { WaitForSingleObject(HANDLE(p.as_raw_handle()), 0) }
                                != WAIT_OBJECT_0
                        {
                            return Ok(Some(p));
                        }
                    }
                }
                return Ok(None);
            }
        }
        pub fn warten(&self) {
            // Ein Mitglied genügt. Nach dessen Ende können neue Enkel existieren.
            // Beim Übergang kann die PID-Liste schon leer sein, obwohl der
            // aktive Zähler noch nachläuft. Begrenztes Nachprüfen nur dann.
            let mut verzoegerung = 1;
            while !self.leer() {
                let p = match self.mitglied() {
                    Ok(Some(p)) => p,
                    Ok(None) if verzoegerung <= 512 => {
                        std::thread::sleep(std::time::Duration::from_millis(verzoegerung));
                        verzoegerung *= 2;
                        continue;
                    }
                    _ => return,
                };
                verzoegerung = 1;
                // SAFETY: Nur auf einen nachgewiesenen, lebenden Prozessgriff warten.
                if unsafe { WaitForSingleObject(HANDLE(p.as_raw_handle()), INFINITE) }
                    != WAIT_OBJECT_0
                {
                    return;
                }
            }
        }
    }

    /// Nur Diagnose: Warum lehnt neu() einen gerade gestarteten Server ab?
    #[test]
    fn diagnose_anmeldung() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        fn kinder(pid: u32, start: u64) -> String {
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut aus = String::new();
            unsafe {
                let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
                let _s = OwnedHandle::from_raw_handle(h.0);
                let mut ok = Process32FirstW(h, &mut e).is_ok();
                while ok {
                    if e.th32ParentProcessID == pid {
                        let n = String::from_utf16_lossy(&e.szExeFile);
                        let t = crate::prozess::start(e.th32ProcessID);
                        let alter = match &t {
                            Ok(Some(t)) if *t < start => "aelter".to_string(),
                            Ok(Some(_)) => "juenger".to_string(),
                            x => format!("{x:?}"),
                        };
                        aus += &format!("[{} {alter}]", n.trim_end_matches('\0'));
                    }
                    ok = Process32NextW(h, &mut e).is_ok();
                }
            }
            aus
        }
        // Waisen: Prozesse, deren Eltern-PID frei ist und neu vergeben werden kann.
        let (mut waisen, mut zu) = (0, String::new());
        unsafe {
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
            let _s = OwnedHandle::from_raw_handle(h.0);
            let mut e = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut alle = vec![];
            let mut ok = Process32FirstW(h, &mut e).is_ok();
            while ok {
                let n = String::from_utf16_lossy(&e.szExeFile);
                alle.push((
                    e.th32ProcessID,
                    e.th32ParentProcessID,
                    n.trim_end_matches('\0').to_string(),
                ));
                ok = Process32NextW(h, &mut e).is_ok();
            }
            for (pid, ppid, n) in &alle {
                if *ppid != 0 && !alle.iter().any(|a| a.0 == *ppid) {
                    waisen += 1;
                    if let Err(e) = prozess(*pid, false) {
                        zu += &format!("[{n}: {e}]");
                    }
                }
            }
        }
        println!("DIAG Waisen {waisen}, davon nicht zu oeffnen: {zu}");
        for (name, flags, warten, anzahl) in [
            ("geerbte Konsole, sofort", 0u32, 0u64, 4000),
            ("CREATE_NO_WINDOW, sofort", 0x0800_0000, 0, 300),
            ("CREATE_NO_WINDOW, nach 100 ms", 0x0800_0000, 100, 30),
            ("DETACHED_PROCESS, nach 100 ms", 0x0000_0008, 100, 30),
        ] {
            let mut arten = std::collections::BTreeMap::<String, u32>::new();
            for _ in 0..anzahl {
                let mut k = Command::new("findstr")
                    .arg("x")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .creation_flags(flags)
                    .spawn()
                    .unwrap();
                std::thread::sleep(std::time::Duration::from_millis(warten));
                let art = match crate::prozess::start(k.id()) {
                    Ok(Some(t)) => match Baum::neu(k.id(), t) {
                        Ok(_) => "ok".into(),
                        Err(e) => format!("ABGELEHNT {e} Kinder {}", kinder(k.id(), t)),
                    },
                    x => format!("Start {x:?}"),
                };
                *arten.entry(art).or_default() += 1;
                k.kill().unwrap();
                k.wait().unwrap();
            }
            for (a, n) in arten {
                println!("DIAG {name}: {n} von {anzahl}: {a}");
            }
        }
    }
}
