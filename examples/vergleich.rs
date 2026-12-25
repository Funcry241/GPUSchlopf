#![forbid(unsafe_code)]
use std::{
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

struct Running {
    child: Child,
    output: BufReader<ChildStdout>,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Running {
    fn start(path: &Path) -> io::Result<Self> {
        let mut child = Command::new(path)
            .arg("--ohne-pause")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = BufReader::new(child.stdout.take().unwrap());
        Ok(Self { child, output })
    }
    fn finish(mut self) -> io::Result<()> {
        self.child.stdin.take();
        io::copy(&mut self.output, &mut io::sink())?;
        if self.child.wait()?.success() {
            Ok(())
        } else {
            Err(io::Error::other("Messprogramm fehlgeschlagen"))
        }
    }
    fn response(&mut self, old: bool) -> io::Result<String> {
        let mut data = String::with_capacity(2400);
        loop {
            let begin = data.len();
            if self.output.read_line(&mut data)? == 0 {
                return Err(io::Error::other(format!("Antwort unvollständig: {data}")));
            }
            if data[begin..].starts_with(if old { "Dauer: " } else { "Ausgabe: " }) {
                return Ok(data);
            }
        }
    }
}

fn identity(data: &str) -> io::Result<Vec<String>> {
    let mut ids: Vec<_> = data
        .lines()
        .filter(|l| l.contains("  (PCI "))
        .map(String::from)
        .collect();
    ids.sort();
    if ids.is_empty()
        || ids.len() != data.matches("VRAM gesamt").count()
        || data.contains("fehlgeschlagen")
        || data.contains("Unvollständige Messung")
        || data.contains("nicht verfügbar.")
    {
        return Err(io::Error::other(format!(
            "Kein vollständiger Vergleich: {data}"
        )));
    }
    Ok(ids)
}
fn report(name: &str, times: &mut [u128]) -> f64 {
    times.sort_unstable();
    let n = times.len();
    let median = (times[n / 2 - 1] + times[n / 2]) as f64 / 2e6;
    println!(
        "{name}: Median {median:.3} ms | p95 {:.3} ms",
        times[(n * 95).div_ceil(100) - 1] as f64 / 1e6
    );
    median
}
fn delta(label: &str, old: f64, new: f64) {
    println!(
        "{label}: {:.6} s {} ({:+.1} %)",
        (old - new).abs() / 1000.,
        if new <= old { "gespart" } else { "länger" },
        (new / old - 1.) * 100.
    );
}
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let r3 = args
        .next()
        .ok_or_else(|| io::Error::other("Pfade zu r3 und Nachfolger angeben"))?;
    let r4 = args
        .next()
        .ok_or_else(|| io::Error::other("Pfad zu aktueller Version fehlt"))?;
    let paths = [Path::new(&r3), Path::new(&r4)];
    let mut ids = None;
    let mut first = [[0; 20]; 2];
    let mut whole = [[0; 20]; 2];
    println!("Gleiche Ausgabe über Pipe, 20 Paare, wechselnde Reihenfolge");
    for i in 0..=20 {
        for j in [i % 2, 1 - i % 2] {
            let start = Instant::now();
            let mut app = Running::start(paths[j])?;
            let data = app.response(j == 0)?;
            let ready = start.elapsed().as_nanos();
            app.finish()?;
            let end = start.elapsed().as_nanos();
            if !data.starts_with(if j == 0 {
                "GPUSchlopf r3 "
            } else {
                concat!("GPUSchlopf r", env!("CARGO_PKG_VERSION_MINOR"), " ")
            }) {
                return Err(io::Error::other("Falsche Version"));
            }
            let key = identity(&data)?;
            if ids.get_or_insert_with(|| key.clone()) != &key {
                return Err(io::Error::other("Geräte abweichend"));
            }
            if i == 0 {
                println!(
                    "Erster beobachteter Start r{}: {:.3} ms",
                    if j == 0 {
                        "3"
                    } else {
                        env!("CARGO_PKG_VERSION_MINOR")
                    },
                    ready as f64 / 1e6
                );
            } else {
                first[j][i - 1] = ready;
                whole[j][i - 1] = end;
            }
        }
    }
    let old = report("r3 bis Antwort", &mut first[0]);
    let new = report("aktuell bis Antwort", &mut first[1]);
    delta("Start", old, new);
    report("r3 bis Ende", &mut whole[0]);
    report("aktuell bis Ende", &mut whole[1]);
    let mut app = Running::start(paths[1])?;
    app.response(false)?;
    let mut fresh = [0; 20];
    let mut cached = [0; 20];
    for i in 0..20 {
        std::thread::sleep(Duration::from_millis(260));
        for cache in [false, true] {
            let start = Instant::now();
            app.child.stdin.as_mut().unwrap().write_all(b"\n")?;
            let data = app.response(false)?;
            let elapsed = start.elapsed().as_nanos();
            if data.contains("Zwischenspeicher") != cache
                || identity(&data)? != *ids.as_ref().unwrap()
            {
                return Err(io::Error::other("Ungültige Folgeabfrage"));
            }
            if cache {
                cached[i] = elapsed;
            } else {
                fresh[i] = elapsed;
            }
        }
    }
    app.finish()?;
    let warm = report("aktuell frische Folgeabfrage", &mut fresh);
    report("aktuell Zwischenspeicher", &mut cached);
    delta("Frische Folgeabfrage gegenüber r3-Neustart", old, warm);
    if warm > old * 1.10 {
        return Err(io::Error::other(
            "Folgeabfrage mehr als 10 % langsamer als r3",
        ));
    }
    Ok(())
}
