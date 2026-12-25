//! Gleicher Prüfcode in zwei Release-Builds. Jeder Lauf hat ein eigenes Buch.
use gpuschlopf::{now, serve, Card, Client};
use std::{
    fs, io,
    path::Path,
    process::Command,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
const PAIRS: usize = 500;
const WARM: usize = 200;
fn probe(dir: &Path) -> io::Result<()> {
    let path = dir.to_path_buf();
    let free = Arc::new(AtomicU64::new(7000));
    let sensor = free.clone();
    thread::spawn(move || {
        serve(path, move || {
            vec![
                Card {
                    bus: 1,
                    free: sensor.load(Ordering::Acquire),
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
        .unwrap()
    });
    for _ in 0..500 {
        if fs::metadata(dir.join("adresse")).is_ok_and(|m| m.len() > 0) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let mut c = Client::connect(dir)?;
    c.refresh()?;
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
    free.store(6000, Ordering::Release);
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
        thread::sleep(Duration::from_millis(11));
    }
    assert_eq!(c.release()?[0], 0);
    drop(c);

    for ns in results.into_iter().chain(cycles) {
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
    if args.len() == 2 && args[0] == "--probe" {
        return probe(Path::new(&args[1]));
    }
    let [old] = &args[..] else {
        return Err(io::Error::other("Pfad zur r13-Probe fehlt"));
    };
    let paths = [Path::new(old).to_path_buf(), std::env::current_exe()?];
    let mut samples = [(); 3].map(|_| [Vec::new(), Vec::new()]);
    for i in [0, 1, 1, 0, 1, 0, 0, 1] {
        let dir = std::env::temp_dir().join(format!("gpu-latenz-{}-{}", std::process::id(), now()));
        fs::create_dir(&dir)?;
        let output = Command::new(&paths[i]).arg("--probe").arg(&dir).output();
        let _ = fs::remove_dir_all(&dir);
        let result = output?;
        if !result.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&result.stderr).into_owned(),
            ));
        }
        let text = String::from_utf8(result.stdout).map_err(io::Error::other)?;
        let lines = text.lines();
        let values = lines
            .map(str::parse::<u128>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)?;
        assert_eq!(values.len(), PAIRS + 2 * WARM);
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
                13 + i,
                ["Paar", "Warm", "Zyklus"][j],
                p99(&mut chunk.to_vec())
            );
        }
    }
    for (name, [mut a, mut b]) in ["Paar", "Warm", "Zyklus"].into_iter().zip(samples) {
        let ax = p99(&mut a);
        let bx = p99(&mut b);
        let k = (a.len() - 1) / 2;
        println!("{name} je n={} | Median r13 {} ns r14 {} ns | p99 r13 {ax} ns r14 {bx} ns | Änderung {:.2} % | Ziel 100 µs {}",a.len(),a[k],b[k],100.*(bx as f64/ax as f64-1.),if bx<=100000{"erreicht"}else{"verfehlt"});
    }
    Ok(())
}
