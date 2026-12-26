#![deny(unsafe_code)]
mod buch;
mod hardware;
mod messwerte;
#[allow(unsafe_code)]
mod nv;
#[cfg(windows)]
#[allow(unsafe_code)]
mod win;
mod zeit;

use std::{
    fmt::Write as _,
    io::{self, BufRead, Write},
    process::ExitCode,
    time::{Duration, Instant},
};
use zeit::Zeit;
const TTL: Duration = Duration::from_millis(250);
fn valid(age: Duration, complete: bool) -> bool {
    complete && age < TTL
}
fn send(out: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(out.as_bytes())?;
    stdout.flush()
}
/// Rückgabewerte von `--dienst` für ein startendes Projekt, siehe DIENST.md.
fn dienst() -> ExitCode {
    use gpuschlopf::Abbruch;
    let ende = |code: u8, text: &dyn std::fmt::Display| {
        eprintln!("{text}");
        ExitCode::from(code)
    };
    let mut s = match nv::Session::open() {
        Ok(s) => s,
        Err(e) => return ende(2, &e),
    };
    let dir = match gpuschlopf::home() {
        Ok(d) => d,
        Err(e) => return ende(4, &e),
    };
    let Err(e) = gpuschlopf::serve(dir, move || s.sensors()) else {
        return ExitCode::SUCCESS;
    };
    let code = match gpuschlopf::abbruch(&e) {
        Some(Abbruch::LaeuftBereits) => 3,
        Some(Abbruch::KeineKarte) => 2,
        Some(Abbruch::Anlauf) => 4,
        None => 1,
    };
    ende(code, &e)
}
fn bilanz() -> io::Result<bool> {
    let mut c = gpuschlopf::Client::connect(&gpuschlopf::home()?)?;
    let lage = c
        .snapshot()
        .ok_or_else(|| io::Error::other("Lage gerade in Änderung"))?;
    let mut out = String::from("Seit Dienststart · GPU-Last aus vorhandenen Stichproben\n");
    for karte in lage[2..].as_chunks::<6>().0.iter().take(lage[1] as usize) {
        let [_, bus, zahl, wechsel, n, summe, extra, _] = c.bilanz(karte[0])?;
        let mittel = if n == 0 {
            "unbekannt".into()
        } else {
            format!("{:.1} %", summe as f64 / n as f64).replace('.', ",")
        };
        writeln!(out,"PCI {bus:08x} · Last {mittel} ({n} Werte) · {zahl} Zusagen · {wechsel} Modellwechsel · Zusatzzeit zugesagt {}",Zeit(extra.saturating_mul(1000))).unwrap();
    }
    send(&out)?;
    Ok(true)
}
fn run() -> io::Result<bool> {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--status-v1") {
        let bad = || io::Error::other("--status-v1 CLIENT_ID [AUFTRAG_ID]");
        if !(3..=4).contains(&args.len()) {
            return Err(bad());
        }
        let client = args[2].parse().map_err(|_| bad())?;
        let job = args
            .get(3)
            .map(|s| s.parse())
            .transpose()
            .map_err(|_| bad())?;
        println!("{}", gpuschlopf::tentakel::status_v1(client, job)?.json());
        return Ok(true);
    }
    if std::env::args().nth(1).as_deref() == Some("--bilanz") {
        return bilanz();
    }
    let started = Instant::now();
    #[cfg(windows)]
    let dxgi = {
        fn query() -> (String, Duration) {
            let t = Instant::now();
            let text = match win::adapters() {
                Ok(list) if list.is_empty() => "DXGI: keine Hardwareadapter gemeldet.".into(),
                Ok(list) => format!("Windows-Grafikadapter (DXGI):\n{}", list.join("\n")),
                Err(e) => format!("DXGI-Abfrage fehlgeschlagen: {e}"),
            };
            (text, t.elapsed())
        }
        std::thread::Builder::new()
            .spawn(query)
            .map_err(|_| query())
    };
    let t = Instant::now();
    let mut session = nv::Session::open();
    let opened = t.elapsed();
    let mut measured = Instant::now();
    if let Ok(s) = session.as_mut() {
        s.refresh();
    }
    let first = measured.elapsed();
    let t = Instant::now();
    let system = hardware::describe();
    let cpu = t.elapsed();
    let mut out = String::with_capacity(2400);
    writeln!(
        out,
        "GpuSchlopf r{} · {} · {} {}\n{system}",
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
    .unwrap();
    #[cfg(windows)]
    {
        let (text, duration) = match dxgi {
            Ok(worker) => worker.join().map_err(|_| io::Error::other("DXGI-Thread"))?,
            Err(result) => result,
        };
        writeln!(
            out,
            "{text}\nDXGI parallel bei verfügbarem Thread: {duration:.3?}"
        )
        .unwrap();
    }
    writeln!(out, "CPU/RAM: {cpu:.3?}").unwrap();
    let mut s = match session {
        Ok(s) => s,
        Err(e) => {
            writeln!(
                out,
                "NVML nicht verfügbar: {e}\nDauer: {}",
                Zeit(started.elapsed().as_micros() as u64)
            )
            .unwrap();
            send(&out)?;
            return Ok(false);
        }
    };
    let identity = opened.saturating_sub(s.loading + s.init);
    writeln!(
        out,
        "NVML Laden: {:.3?} | Init: {:.3?} | Geräte: {identity:.3?} | Sensoren: {first:.3?}",
        s.loading, s.init
    )
    .unwrap();
    out.push_str("Eingabetaste aktualisiert · q beendet · – = nicht verfügbar\n");
    let mut snapshot = String::with_capacity(1200);
    let mut book = buch::Buch::default();
    let mut initial = true;
    let input = io::stdin();
    let mut stdin = input.lock();
    let mut command = String::new();
    let mut start = started;
    loop {
        let age = measured.elapsed();
        let cached = !initial && command.trim().is_empty() && valid(age, s.complete());
        if !cached {
            if !initial {
                measured = Instant::now();
                s.refresh();
            }
            snapshot.clear();
            s.render(&mut snapshot, initial);
        }
        if cached {
            writeln!(out, "Zwischenspeicher · Alter {} ms", age.as_millis()).unwrap();
        } else {
            out.push_str("Frische Abfrage\n");
        }
        if !command.trim().is_empty() {
            let status = book.auftrag(&command, |bus| s.free(bus));
            match status {
                Ok(msg) => writeln!(out, "{msg}"),
                Err(msg) => writeln!(out, "Abgelehnt: {msg}"),
            }
            .unwrap();
        }
        out.push_str(&snapshot);
        book.zeige(&mut out);
        if !s.complete() {
            out.push_str("Unvollständige Messung\n");
        }
        writeln!(
            out,
            "Dauer bis Ausgabe: {}",
            Zeit(start.elapsed().as_micros() as u64)
        )
        .unwrap();
        let t = Instant::now();
        send(&out)?;
        let printed = t.elapsed();
        let total = start.elapsed();
        // Der Abschluss markiert im Pipe-Vergleich das Ende einer Antwort.
        send(&format!(
            "Ausgabe: {printed:.3?} | Fertig: {}\n",
            Zeit(total.as_micros() as u64)
        ))?;
        initial = false;
        out.clear();
        command.clear();
        if stdin.read_line(&mut command)? == 0 || command.trim().eq_ignore_ascii_case("q") {
            break;
        }
        start = Instant::now();
    }
    let complete = s.complete();
    let t = Instant::now();
    drop(s);
    send(&format!("NVML-Abbau: {:.3?}\n", t.elapsed()))?;
    Ok(complete)
}
fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--dienst") {
        return dienst();
    }
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_grenze() {
        assert!(valid(Duration::from_millis(249), true));
        assert!(!valid(TTL, true));
        assert!(!valid(Duration::ZERO, false));
    }
    #[test]
    fn zeitformat() {
        assert_eq!(Zeit(300000).to_string(), "0,300 s");
        assert_eq!(Zeit(325).to_string(), "325 µs");
    }
}
