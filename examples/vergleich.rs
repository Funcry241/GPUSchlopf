#![forbid(unsafe_code)]
use std::{
    path::Path,
    process::{Command, ExitCode},
    time::Instant,
};

struct Sample {
    us: u128,
    ids: Vec<String>,
    inner: u64,
    key: Option<String>,
}
fn micros(raw: &str) -> Option<u64> {
    for (unit, factor) in [
        ("ms", 1000.),
        ("µs", 1.),
        ("us", 1.),
        ("ns", 0.001),
        ("s", 1e6),
    ] {
        if let Some(number) = raw.strip_suffix(unit) {
            let x = number.parse::<f64>().ok()? * factor;
            return (x.is_finite() && x > 0.).then(|| x.round() as u64);
        }
    }
    None
}
fn run(path: &Path, version: &str, missing: bool) -> Result<Sample, String> {
    let t = Instant::now();
    let out = Command::new(path)
        .args(["--ohne-pause", "--zeiten"])
        .output()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let us = t.elapsed().as_micros();
    let s = String::from_utf8_lossy(&out.stdout);
    let errors = String::from_utf8_lossy(&out.stderr);
    if !s.starts_with(&format!("GPUSchlopf {version} "))
        || out.status.code() != Some(if missing { 1 } else { 0 })
    {
        return Err(format!(
            "{version}: unerwarteter Status {}\n{s}\n{errors}",
            out.status
        ));
    }
    #[cfg(windows)]
    if !s.contains("Windows-Grafikadapter") && !s.contains("DXGI: keine Hardwareadapter") {
        return Err(format!(
            "Windows-Abfrage {version} fehlgeschlagen: {errors}"
        ));
    }
    if missing
        && !(errors.contains("nicht gefunden")
            || errors.contains("nvml.dll fehlt")
            || errors.contains("No such file")
            || errors.contains("cannot open shared object file"))
    {
        return Err(format!("Unbekannter Ausfall: {errors}"));
    }
    let mut ids: Vec<_> = s
        .lines()
        .filter_map(|line| {
            let (name, bus) = line.split_once("  (PCI ")?;
            Some(format!("{name}/{}", bus.split([',', ')']).next()?))
        })
        .collect();
    ids.sort();
    if !missing && (ids.is_empty() || ids.len() != s.matches("VRAM gesamt").count()) {
        return Err(format!("Unvollständige GPU-Messung: {s}"));
    }
    let inner = s
        .lines()
        .find_map(|x| x.strip_prefix("Gesamt ab main: ").and_then(micros))
        .ok_or("Innere Zeit fehlt")?;
    let key = s
        .lines()
        .find_map(|x| x.strip_prefix("Messkennung: ").map(str::to_owned));
    Ok(Sample {
        us,
        ids,
        inner,
        key,
    })
}

fn compare(dir: &Path, missing: bool) -> Result<(), String> {
    let exe = |name: &str| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let variants = [(exe("r2"), "r2"), (exe("gpuschlopf"), "r3")];
    let mut reference = None;
    let mut key = None;
    let mut inner = [0u64; 20];
    let mut samples = [[0u128; 20]; 2];
    println!(
        "{}",
        if missing {
            "Nur Fehlerpfad ohne NVIDIA-Bibliothek"
        } else {
            "Vollständiger Prozessstart mit NVIDIA-Abfrage"
        }
    );
    for round in 0..=20 {
        for i in [round % 2, 1 - round % 2] {
            let (path, version) = &variants[i];
            let Sample {
                us,
                ids,
                inner: time,
                key: id,
            } = run(path, version, missing)?;
            if i == 1 && !missing {
                let id = id.ok_or("Messkennung fehlt")?;
                if key.get_or_insert_with(|| id.clone()) != &id {
                    return Err("Messkennung geändert".into());
                }
            }
            if i == 0 && round > 0 {
                inner[round - 1] = time;
            }
            if reference.get_or_insert_with(|| ids.clone()) != &ids {
                return Err(format!("Abweichende Geräte: {reference:?} und {ids:?}"));
            }
            if round > 0 {
                samples[i][round - 1] = us;
            }
        }
    }
    println!("Geräte: {:?}", reference.unwrap());
    for (i, s) in samples.iter_mut().enumerate() {
        println!("{} µs: {s:?}", variants[i].1);
        s.sort_unstable();
        println!(
            "Median {:.3} ms | p95 {:.3} ms",
            median(s) / 1000.0,
            s[18] as f64 / 1000.0
        );
    }
    println!(
        "Zeitänderung r3 gegenüber r2: {:+.1} %",
        100.0 * (median(&samples[1]) / median(&samples[0]) - 1.0)
    );
    if let Some(key) = key {
        inner.sort_unstable();
        let base = inner[9].midpoint(inner[10]);
        std::fs::write(dir.join("r2.referenz"), format!("{base}\n{key}"))
            .map_err(|e| e.to_string())?;
        println!("Lokale r2-Referenz ab main: {base} µs");
    }
    if median(&samples[1]) > 1.10 * median(&samples[0]) {
        return Err("Median mehr als 10 % über r2".into());
    }
    Ok(())
}
fn median(s: &[u128; 20]) -> f64 {
    (s[9] + s[10]) as f64 / 2.0
}
fn main() -> ExitCode {
    let missing = std::env::args_os().any(|a| a == "--ohne-treiber");
    let exe = std::env::current_exe().unwrap();
    let result = compare(exe.parent().unwrap(), missing);
    if let Err(e) = &result {
        eprintln!("{e}");
    }
    if cfg!(windows) && !std::env::args_os().any(|a| a == "--ohne-pause") {
        println!("Zum Schließen Eingabetaste drücken.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
