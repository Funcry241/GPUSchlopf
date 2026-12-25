#![deny(unsafe_code)]
mod messwerte;
#[cfg(windows)]
#[allow(unsafe_code)]
mod win;
mod zeit;
use messwerte::{Card, Memory};
use nvml_wrapper::{enum_wrappers::device::TemperatureSensor, Nvml};
use std::{process::ExitCode, time::Instant};

fn open() -> Result<Nvml, String> {
    #[cfg(windows)]
    let result = Nvml::builder().lib_path(win::library()?.as_os_str()).init();
    #[cfg(not(windows))]
    let result = Nvml::init();
    result.map_err(|e| format!("NVML: {e}"))
}

fn read(nv: &Nvml, index: u32) -> Result<Card, nvml_wrapper::error::NvmlError> {
    let d = nv.device_by_index(index)?;
    Ok(Card {
        name: d.name()?,
        bus: d.pci_info()?.bus_id,
        memory: d.memory_info().ok().map(|m| Memory {
            total: m.total,
            used: m.used,
            free: m.free,
        }),
        load: d.utilization_rates().ok().map(|u| u.gpu),
        temp: d.temperature(TemperatureSensor::Gpu).ok(),
        power: d.power_usage().ok(),
    })
}

fn nvidia() -> Result<Option<String>, String> {
    let nv = open()?;
    let count = nv.device_count().map_err(|e| e.to_string())?;
    if count == 0 {
        return Err("Keine NVIDIA-Geräte gemeldet.".into());
    }
    let driver = nv.sys_driver_version().unwrap_or_else(|_| "–".into());
    println!("\nNVIDIA-Messwerte (– = nicht verfügbar)");
    let mut key = format!(
        "r3/{}/{}/{driver}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let mut complete = driver != "–";
    let mut failed = false;
    for index in 0..count {
        match read(&nv, index) {
            Ok(card) => {
                use std::fmt::Write;
                complete &= card.memory.is_some();
                write!(key, "/{}/{}", card.bus, card.name).unwrap();
                println!("\n{card} · Treiber {driver}");
            }
            Err(e) => {
                eprintln!("NVIDIA-Gerät {index}: {e}");
                failed = true;
            }
        }
    }
    if failed {
        Err("Bestandsaufnahme unvollständig.".into())
    } else {
        Ok(complete.then_some(key))
    }
}

fn main() -> ExitCode {
    let start = Instant::now();
    let mut timing = false;
    let mut pause = cfg!(windows);
    for a in std::env::args_os().skip(1) {
        if a == "--zeiten" {
            timing = true;
        }
        if a == "--ohne-pause" {
            pause = false;
        }
    }
    println!(
        "GPUSchlopf r3 · {} · {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    #[cfg(not(windows))]
    let dxgi_ok = true;
    #[cfg(windows)]
    let dxgi_ok = {
        let t = timing.then(Instant::now);
        let adapters = win::adapters();
        let success = adapters.is_ok();
        match adapters {
            Ok(list) if list.is_empty() => println!("DXGI: keine Hardwareadapter gemeldet."),
            Ok(list) => {
                println!("Windows-Grafikadapter (DXGI):");
                for name in list {
                    println!("{name}");
                }
            }
            Err(e) => eprintln!("DXGI-Abfrage fehlgeschlagen: {e}"),
        }
        if let Some(t) = t {
            println!("DXGI: {:.3?}", t.elapsed());
        }
        success
    };
    let t = timing.then(Instant::now);
    let result = nvidia();
    let elapsed = t.map(|x| x.elapsed());
    let reference = match &result {
        Ok(Some(key)) if dxgi_ok => {
            if timing {
                println!("Messkennung: {key}");
            }
            zeit::reference(key)
        }
        _ => None,
    };
    let now = start.elapsed().as_micros() as u64;
    let status = match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    };
    if let Some(duration) = elapsed {
        println!("NVML inklusive Ausgabe: {duration:.3?}\nGesamt ab main: {now}us");
    }
    print!("Dauer: {}", zeit::Zeit(now));
    if let Some(old) = reference {
        println!(
            " | gegenüber r2 ({}): {}",
            zeit::Zeit(old),
            zeit::delta(old, now)
        );
    } else {
        println!(" | kein passender r2-Vergleich");
    }
    if pause {
        println!("\nZum Schließen Eingabetaste drücken.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    status
}
