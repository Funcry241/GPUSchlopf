//! Isolierte Leistungs- und Ausfallprobe. Keine Modellaufrufe.
use gpuschlopf::{home, now, Client, Plan};
use std::{
    hint::black_box,
    io,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
fn stats(name: &str, v: &mut [u128], target: u128) -> u128 {
    v.sort_unstable();
    let p99 = v[(v.len() * 99).div_ceil(100) - 1];
    let median = v[v.len() / 2];
    println!("{name} · n={} · Median {median} ns · p99 {p99} ns", v.len());
    if target > 0 {
        println!(
            "Ziel {target} ns · {}",
            if p99 <= target {
                "erreicht"
            } else {
                "verfehlt"
            }
        )
    }
    median
}
fn plan() {
    let mut p = Plan::default();
    for id in 1..=1000 {
        p.submit(id, [2, 0, 500, id, 500, 10, u64::from(id == 998), 0], 1)
    }
    let mut times = Vec::with_capacity(10000);
    for _ in 0..10000 {
        let t = Instant::now();
        let selected = black_box(&p).first(1, 2048, black_box(&[1, 2]));
        times.push(t.elapsed().as_nanos());
        assert_eq!(selected, Some(998))
    }
    stats("Auswahl aus 1000", &mut times, 10000);
}
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn start(exe: &Path, root: &Path) -> io::Result<(Server, Client)> {
    let dir = root.join(".gpuschlopf");
    let _ = std::fs::remove_file(dir.join("adresse"));
    let mut server = Server(
        Command::new(exe)
            .env("LOCALAPPDATA", root)
            .env("HOME", root)
            .arg("--dienst")
            .spawn()?,
    );
    for _ in 0..500 {
        if server.0.try_wait()?.is_some() {
            break;
        }
        if dir.join("adresse").exists() {
            if let Ok(c) = Client::connect(&dir) {
                return Ok((server, c));
            }
        }
        thread::sleep(Duration::from_millis(10))
    }
    Err(io::Error::other("Dienststart fehlgeschlagen"))
}
fn probe(exe: &Path, root: &Path) -> io::Result<()> {
    let (server, mut c) = start(exe, root)?;
    let dir = root.join(".gpuschlopf");
    let mut status = Vec::with_capacity(10000);
    for _ in 0..10000 {
        let t = Instant::now();
        let s = black_box(c.snapshot());
        status.push(t.elapsed().as_nanos());
        assert!(s.is_some())
    }
    let fast = stats("Lagebild", &mut status, 1000);
    let mut fresh = Vec::new();
    for _ in 0..100 {
        let t = Instant::now();
        c.refresh()?;
        fresh.push(t.elapsed().as_nanos())
    }
    let slow = stats("Frische Treibermessung", &mut fresh, 0);
    println!(
        "Medianunterschied frisch gegenüber vorhandener Messung {:.6} ms",
        (slow as f64 - fast as f64) / 1e6
    );
    let mut grants = Vec::new();
    let mut sync = Vec::new();
    let mut rest = Vec::new();
    let mut total = Vec::new();
    for i in 1..=500 {
        let t = Instant::now();
        let r = c.reserve(0, 1, i, 1)?;
        let elapsed = t.elapsed().as_nanos();
        grants.push(elapsed);
        sync.push(r[7] as u128);
        rest.push(elapsed.saturating_sub(r[7] as u128));
        assert_eq!(r[0], 0);
        assert_eq!(c.release()?[0], 0);
        total.push(t.elapsed().as_nanos());
    }
    stats(
        "Anfrage bis Zusage einschließlich Buchführung",
        &mut grants,
        100000,
    );
    stats("Davon Zeitbuch und Zusagedatei", &mut sync, 0);
    stats("Übrige Anfragezeit", &mut rest, 0);
    stats("Zusage und Freigabe", &mut total, 100000);
    println!("Für 1 Prozent Verwaltung bei 10 ms Arbeit mindestens {} Aufträge je Stapel (rechnerisch bei p99)",total[494].div_ceil(100000));
    let s = c.snapshot().unwrap();
    let row = s[2..]
        .as_chunks::<6>()
        .0
        .iter()
        .find(|r| r[2] > 2048 && r[0] != 0)
        .ok_or_else(|| io::Error::other("Keine geeignete Karte"))?;
    let bus = row[0];
    let size = row[2] * 2 / 3;
    let mut child = Command::new(std::env::current_exe()?)
        .env("LOCALAPPDATA", root)
        .env("HOME", root)
        .args(["abbruch", &bus.to_string(), &size.to_string()])
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("bereit").exists() {
        if Instant::now() > deadline || child.try_wait()?.is_some() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("Probeclient"));
        }
        thread::sleep(Duration::from_millis(10))
    }
    drop(c);
    drop(server);
    let result = start(exe, root);
    let (server, mut b) = match result {
        Ok(ok) => ok,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
    };
    let refused = b.reserve(bus, size, 2000, size);
    child.kill()?;
    child.wait()?;
    assert_eq!(refused?[0], 2);
    b.refresh()?;
    let answer = b.reserve(bus, size, 2000, size)?;
    if answer[0] != 0 {
        return Err(io::Error::other("Freigabe nach Abbruch noch unbestätigt. Bei schwankendem Fremdverbrauch erneut prüfen."));
    }
    b.release()?;
    drop(b);
    drop(server);
    println!("Dienstneustart, konkurrierende Zusage und Clientabbruch geprüft");
    Ok(())
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [op, bus, mib] = &args[..] {
        assert_eq!(op, "abbruch");
        let dir = home()?;
        let mut c = Client::connect(&dir)?;
        let size = mib.parse().unwrap();
        assert_eq!(c.reserve(bus.parse().unwrap(), size, 1001, size)?[0], 0);
        std::fs::write(dir.join("bereit"), b"1")?;
        thread::sleep(Duration::from_secs(30));
        return Ok(());
    }
    plan();
    if let [exe] = &args[..] {
        let dir = std::env::temp_dir().join(format!("gpu-probe-{}-{}", std::process::id(), now()));
        std::fs::create_dir(&dir)?;
        let result = probe(Path::new(exe), &dir);
        let _ = std::fs::remove_dir_all(dir);
        result?
    }
    Ok(())
}
