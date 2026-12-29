//! Gleicher Prüfcode in zwei Release-Builds. Jeder Lauf hat ein eigenes Buch.
use gpuschlopf::{now, serve, Card, Client};
use std::{
    fs, io,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};
const PAIRS: usize = 500;
const WARM: usize = 200;
fn dienst(dir: &Path) -> io::Result<()> {
    // Gleiche simulierte Belegung in beiden Revisionen. Der Marker wird
    // ausschließlich bei der Sensormessung und nur bis zur Belegung gelesen.
    let marker = dir.join("belegt");
    let mut free = 7000;
    serve(dir.to_owned(), move || {
        if free == 7000 && marker.exists() {
            free = 6000;
        }
        vec![
            Card {
                bus: 1,
                free,
                total: 8192,
                ..Default::default()
            },
            Card {
                bus: 2,
                free: 24000,
                total: 24576,
                ..Default::default()
            },
        ]
    })
}
fn probe(dir: &Path) -> io::Result<()> {
    for _ in 0..500 {
        if fs::metadata(dir.join("adresse")).is_ok_and(|m| m.len() > 0) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let t = Instant::now();
    let mut c = Client::connect(dir)?;
    let verbinden = t.elapsed().as_nanos();
    c.refresh()?;
    let mut innen = Vec::with_capacity(WARM);
    let mut cycles = Vec::with_capacity(WARM);
    let mut results = Vec::with_capacity(PAIRS + WARM);
    for i in 1..=PAIRS {
        let t = Instant::now();
        let r = c.reserve(0, 1, i as u64, 1)?;
        assert_eq!(r[0], 0);
        let a = c.release()?;
        let dt = t.elapsed().as_nanos();
        assert_eq!(a[0], 0);
        results.push(dt)
    }
    assert_eq!(c.reserve(1, 1000, 1111, 2000)?[0], 0);
    fs::write(dir.join("belegt"), [])?;
    assert_eq!(c.occupied()?[0], 0);
    assert_eq!(c.warm()?[0], 0);
    thread::sleep(Duration::from_millis(1020));
    for _ in 0..WARM {
        let t = Instant::now();
        let r = c.resume(10)?;
        let dt = t.elapsed().as_nanos();
        assert_eq!(r[0], 0);
        results.push(dt);
        assert_eq!(c.warm()?[0], 0);
        cycles.push(t.elapsed().as_nanos());
        innen.push(u128::from(r[7]));
        thread::sleep(Duration::from_millis(11));
    }
    assert_eq!(c.release()?[0], 0);
    drop(c);

    println!("{verbinden}");
    for ns in results.into_iter().chain(cycles).chain(innen) {
        println!("{ns}")
    }
    Ok(())
}
fn p99(v: &mut [u128]) -> u128 {
    v.sort_unstable();
    v[(v.len() * 99).div_ceil(100) - 1]
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 2 && args[0] == "--dienstprobe" {
        return dienst(Path::new(&args[1]));
    }
    if args.len() == 2 && args[0] == "--probe" {
        return probe(Path::new(&args[1]));
    }
    let [old] = &args[..] else {
        return Err(io::Error::other("Pfad zur r17-Probe fehlt"));
    };
    let paths = [Path::new(old).to_path_buf(), std::env::current_exe()?];
    let mut phasen = Vec::new();
    let mut samples = [(); 3].map(|_| [Vec::new(), Vec::new()]);
    for i in [0, 1, 1, 0, 1, 0, 0, 1] {
        let dir = std::env::temp_dir().join(format!("gpu-latenz-{}-{}", std::process::id(), now()));
        fs::create_dir(&dir)?;
        let mut server = Command::new(&paths[i])
            .arg("--dienstprobe")
            .arg(&dir)
            .spawn()?;
        let output = Command::new(&paths[i]).arg("--probe").arg(&dir).output();
        let _ = server.kill();
        server.wait()?;
        let _ = fs::remove_dir_all(&dir);
        let result = output?;
        if !result.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&result.stderr).into_owned(),
            ));
        }
        let text = String::from_utf8(result.stdout).map_err(io::Error::other)?;
        let mut lines = text.lines();
        let verbinden = lines
            .next()
            .ok_or_else(|| io::Error::other("Verbindungszeit fehlt"))?
            .parse::<u128>()
            .map_err(io::Error::other)?;
        println!("r{} Verbindungsaufbau {verbinden} ns", 17 + i);
        let values = lines
            .map(str::parse::<u128>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)?;
        assert_eq!(values.len(), PAIRS + 3 * WARM);
        let (values, innen) = values.split_at(PAIRS + 2 * WARM);
        if i == 1 {
            assert!(
                innen.iter().any(|&v| v > 0),
                "Kein bestätigter r18-Ereigniskanal"
            );
            phasen.extend(
                values[PAIRS..PAIRS + WARM]
                    .iter()
                    .copied()
                    .zip(innen.iter().copied()),
            );
        }
        for (j, chunk) in [
            &values[..PAIRS],
            &values[PAIRS..PAIRS + WARM],
            &values[PAIRS + WARM..],
        ]
        .iter()
        .enumerate()
        {
            samples[j][i].extend_from_slice(chunk);
            println!(
                "r{} {} p99 {} ns",
                17 + i,
                ["Paar", "Warm", "Zyklus"][j],
                p99(&mut chunk.to_vec())
            );
        }
    }
    let mut dienst: Vec<_> = phasen.iter().map(|&(_, d)| d).collect();
    let mut weg: Vec<_> = phasen
        .iter()
        .map(|&(gesamt, d)| gesamt.saturating_sub(d))
        .collect();
    let lang = phasen.iter().filter(|&&(g, _)| g > 100000).count();
    let aussen = phasen
        .iter()
        .filter(|&&(g, d)| g > 100000 && d < g / 2)
        .count();
    println!("Warm r18 p99 Dienst {} ns, Rest {} ns. Ueber 100 us {lang}, davon ueberwiegend ausserhalb des Dienstes {aussen}",p99(&mut dienst),p99(&mut weg));
    for (name, [mut a, mut b]) in ["Paar", "Warm", "Zyklus"].into_iter().zip(samples) {
        let ax = p99(&mut a);
        let bx = p99(&mut b);
        let k = (a.len() - 1) / 2;
        println!("{name} je n={} | Median r17 {} ns r18 {} ns | p99 r17 {ax} ns r18 {bx} ns | Änderung {:.2} % | Ziel 100 µs {}",a.len(),a[k],b[k],100.*(bx as f64/ax as f64-1.),if bx<=100000{"erreicht"}else{"verfehlt"});
    }
    Ok(())
}
