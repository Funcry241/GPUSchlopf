#![forbid(unsafe_code)]
use std::path::PathBuf;
use std::process::{Command, ExitCode};

const FIELDS: &str = "name,pci.bus_id,driver_version,memory.total,memory.used,memory.free,utilization.gpu,temperature.gpu,power.draw";

fn parse(line: &str) -> Result<String, String> {
    let fields: Vec<_> = line.rsplitn(9, ',').map(str::trim).collect();
    let [power, temp, load, free, used, total, driver, bus, name] = fields.as_slice() else {
        return Err("unvollständige Messzeile".into());
    };
    if name.is_empty() || bus.is_empty() || name.contains(',') {
        return Err("ungültige Gerätekennung oder Spaltenzahl".into());
    }
    let metric = |raw: &str, unit: &str| -> Result<String, String> {
        match raw.trim_matches(['[', ']']) {
            "N/A" | "Not Supported" | "Not Available" | "" => Ok("–".into()),
            _ if raw.parse::<f64>().is_ok_and(f64::is_finite) => Ok(format!("{raw} {unit}")),
            _ => Err(format!("unbekannter Messwert {raw}")),
        }
    };
    Ok(format!("{name}  (PCI {bus}, Treiber {driver})\n  VRAM gesamt {} | belegt {} | frei {}\n  GPU-Last {} | Temperatur {} | Leistung {}",
        metric(total,"MiB")?,metric(used,"MiB")?,metric(free,"MiB")?,
        metric(load,"%")?,metric(temp,"°C")?,metric(power,"W")?))
}

#[cfg(windows)]
fn smi() -> Result<PathBuf, String> {
    let system =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot fehlt")?).join("System32");
    let mut ps = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"));
    ps.args(["-NoProfile","-NonInteractive","-Command",
        "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; Get-CimInstance Win32_VideoController -ErrorAction Stop | Select-Object -ExpandProperty Name"]);
    match ps.output() {
        Ok(out) if out.status.success() && !out.stdout.is_empty() => println!(
            "Windows-Grafikadapter:\n{}",
            String::from_utf8_lossy(&out.stdout).trim()
        ),
        _ => eprintln!("Windows-Geräteliste nicht verfügbar."),
    }
    let mut paths = vec![system.join("nvidia-smi.exe")];
    if let Some(dir) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(dir).join(r"NVIDIA Corporation\NVSMI\nvidia-smi.exe"));
    }
    paths
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "nvidia-smi.exe in den NVIDIA-Standardpfaden nicht gefunden.".into())
}

#[cfg(not(windows))]
fn smi() -> Result<PathBuf, String> {
    Ok("nvidia-smi".into())
}

fn inventory() -> Result<(), String> {
    let out = Command::new(smi()?)
        .arg(format!("--query-gpu={FIELDS}"))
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
    let raw = String::from_utf8_lossy(&out.stdout);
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
    println!(
        "GPUSchlopf r1 · {} · {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let status = match inventory() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    };
    if cfg!(windows) && !std::env::args_os().any(|a| a == "--ohne-pause") {
        println!("\nZum Schließen Eingabetaste drücken.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speicher_und_sensoren() {
        let s = parse("GPU A, 01:00.0, 555, 8192, 500, 7600, 12, 46, 37.25\r").unwrap();
        for field in [
            "GPU A",
            "01:00.0",
            "555",
            "gesamt 8192 MiB",
            "belegt 500 MiB",
            "frei 7600 MiB",
            "12 %",
            "46 °C",
            "37.25 W",
        ] {
            assert!(s.contains(field), "{field}");
        }
    }
    #[test]
    fn fehlend_ist_nicht_null() {
        let s = parse("GPU B, 02:00.0, 555, 24000, 0, N/A, 0, [Not Supported], [N/A]").unwrap();
        assert!(s.contains("frei –"));
        assert!(s.contains("0 %"));
        assert_eq!(s.matches('–').count(), 3);
    }
    #[test]
    fn fehlerhafte_daten() {
        for line in [
            "",
            "GPU, 01",
            "GPU, 01, 555, 1, 2, 3, 4, 5, NaN",
            "GPU, 01, 555, 1, 2, 3, 4, 5, 6, 7",
        ] {
            assert!(parse(line).is_err());
        }
    }
}
