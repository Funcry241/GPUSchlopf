#![forbid(unsafe_code)]
mod messung;
use messung::parse;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use std::time::Instant;
const QUERY: &str = "--query-gpu=name,pci.bus_id,driver_version,memory.total,memory.used,memory.free,utilization.gpu,temperature.gpu,power.draw";

#[cfg(windows)]
fn system32() -> Result<PathBuf, String> {
    Ok(PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot fehlt")?).join("System32"))
}

#[cfg(windows)]
fn adapters() -> Result<String, String> {
    let system = system32()?;
    let mut ps = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"));
    ps.args(["-NoProfile","-NonInteractive","-Command",
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; Get-CimInstance Win32_VideoController -ErrorAction Stop | Select-Object -ExpandProperty Name"]);
    match ps.output() {
        Ok(out) if out.status.success() && !out.stdout.is_empty() => {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        }
        _ => Err("Windows-Geräteliste nicht verfügbar.".into()),
    }
}

#[cfg(windows)]
fn smi() -> Result<PathBuf, String> {
    let standard = system32()?.join("nvidia-smi.exe");
    if standard.is_file() {
        return Ok(standard);
    }
    std::env::var_os("ProgramFiles")
        .map(|dir| PathBuf::from(dir).join(r"NVIDIA Corporation\NVSMI\nvidia-smi.exe"))
        .filter(|p| p.is_file())
        .ok_or_else(|| "nvidia-smi.exe in den NVIDIA-Standardpfaden nicht gefunden.".into())
}

#[cfg(not(windows))]
fn smi() -> Result<PathBuf, String> {
    Ok("nvidia-smi".into())
}

fn query() -> Result<Vec<u8>, String> {
    let out = Command::new(smi()?)
        .arg(QUERY)
        .arg("--format=csv,noheader,nounits")
        .output()
        .map_err(|e| format!("nvidia-smi konnte nicht starten ({e})"))?;
    if !out.status.success() {
        return Err(format!(
            "nvidia-smi {}: {} {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim(),
            String::from_utf8_lossy(&out.stdout).trim()
        ));
    }
    Ok(out.stdout)
}

fn inventory(timing: bool) -> Result<(), String> {
    #[cfg(windows)]
    let windows = std::thread::Builder::new().spawn(|| {
        let start = Instant::now();
        (adapters(), start.elapsed())
    });
    let start = Instant::now();
    let data = query();
    let elapsed = start.elapsed();
    #[cfg(windows)]
    {
        let (names, time) = match windows {
            Ok(worker) => worker.join().map_err(|_| "Windows-Abfrage abgebrochen")?,
            Err(_) => {
                let t = Instant::now();
                (adapters(), t.elapsed())
            }
        };
        match names {
            Ok(list) => println!("Windows-Grafikadapter:\n{list}"),
            Err(e) => eprintln!("{e}"),
        }
        if timing {
            println!("Windows/CIM: {time:.3?}");
        }
    }
    if timing {
        println!("NVIDIA-Abfrage: {elapsed:.3?}");
    }
    let bytes = data?;
    let raw = String::from_utf8_lossy(&bytes);
    if raw.trim().is_empty() {
        return Err("Keine NVIDIA-Geräte gemeldet.".into());
    }
    println!("\nNVIDIA-Messwerte (– = nicht verfügbar)");
    let mut failed = false;
    for line in raw.lines().filter(|s| !s.trim().is_empty()) {
        match parse(line) {
            Ok(card) => println!("\n{card}"),
            Err(e) => {
                eprintln!("Messfehler: {e}");
                failed = true;
            }
        }
    }
    if failed {
        Err("Bestandsaufnahme unvollständig.".into())
    } else {
        Ok(())
    }
}

fn main() -> ExitCode {
    let start = Instant::now();
    let timing = std::env::args_os().any(|a| a == "--zeiten");
    println!(
        "GPUSchlopf r2 · {} · {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let status = match inventory(timing) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    };
    if timing {
        println!("Gesamt ab main: {:.3?}", start.elapsed());
    }
    if cfg!(windows) && !std::env::args_os().any(|a| a == "--ohne-pause") {
        println!("\nZum Schließen Eingabetaste drücken.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    status
}
