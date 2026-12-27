//! Der Helfer lädt und prüft im Hintergrund. Nur die Oberfläche kann die
//! Einmalzusage schreiben, nachdem ihr eigener Host im Leerlauf beendet wurde.
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;

static READY: Mutex<Option<ChildStdin>> = Mutex::new(None);
pub const VERSION: &str = include_str!("VERSION");
extern "C" {
    fn tray_update_result(status: i32) -> i32;
}

// Die lokal eingebettete Bauanleitung bleibt auch beim Wechsel des
// Quellstands gültig. Keine heruntergeladene PowerShell-Datei ausführen.
const HELPER: &str = concat!(
    "function Invoke-LocalBuild {\n",
    include_str!("build-windows.ps1"),
    "\n}\n",
    include_str!("update.ps1")
);

fn check(busy: bool) -> std::io::Result<()> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| std::io::Error::other("SystemRoot"))?;
    let ps = std::path::PathBuf::from(win).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let exe = std::env::current_exe()?;
    let mut helper = Command::new(ps)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(HELPER)
        .env("GPU_TRAY_PATH", &exe)
        .env("GPU_TRAY_BUSY", if busy { "1" } else { "0" })
        .env("GPU_TRAY_VERSION", VERSION.trim())
        .env("GPU_TRAY_PID", std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut status = String::new();
    if let Some(output) = helper.stdout.take() {
        let _ = BufReader::new(output).read_line(&mut status);
    }
    if status.trim() == "READY" {
        *READY.lock().unwrap() = helper.stdin.take();
        if unsafe { tray_update_result(1) } == 0 {
            READY.lock().unwrap().take();
        }
    }
    drop(helper.stdin.take());
    let ok = helper.wait()?.success();
    if status.trim() != "READY" {
        let result = match (ok, status.trim()) {
            (true, "CURRENT") => 0,
            (true, "BUSY") => 2,
            (_, "BUILD") => -2,
            (_, "CHECKS") => -3,
            _ => -1,
        };
        unsafe { tray_update_result(result) };
    }
    Ok(())
}

#[no_mangle]
pub extern "C" fn tray_check_update(busy: i32) -> i32 {
    std::thread::Builder::new()
        .spawn(move || {
            if check(busy != 0).is_err() {
                unsafe { tray_update_result(-1) };
            }
        })
        .is_ok() as i32
}

#[no_mangle]
pub extern "C" fn tray_update_ready() -> i32 {
    READY.lock().unwrap().is_some() as i32
}

#[no_mangle]
pub extern "C" fn tray_update_finish(install: i32) -> i32 {
    let Some(mut pipe) = READY.lock().unwrap().take() else {
        return 0;
    };
    (install != 0 && pipe.write_all(b"GO\n").is_ok()) as i32
}
