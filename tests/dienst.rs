#![cfg(windows)]
use gpuschlopf::*;
use std::{thread, time::Duration};
#[test]
fn gemeinsames_lagebild() {
    let dir = std::env::temp_dir().join(format!("gpu-test-{}-{}", std::process::id(), now()));
    let path = dir.clone();
    thread::spawn(move || {
        let mut n = 0;
        serve(path, move || {
            n += 1;
            vec![Card {
                bus: 1,
                free: 7000 - n,
                total: 8192,
                ..Card::default()
            }]
        })
        .unwrap();
    });
    for _ in 0..200 {
        if dir.join("adresse").exists() && std::fs::metadata(dir.join("adresse")).unwrap().len() > 0
        {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let mut leser = Client::beobachten(&dir).unwrap();
    assert!(!leser.ereigniskanal());
    assert!(leser.reserve(1, 1, 1, 1).is_err());
    assert_eq!(leser.bilanz(1).unwrap()[2], 0);
    assert!(!std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("client-")));
    drop(leser);
    let mut a = Client::connect(&dir).unwrap();
    let mut b = Client::connect(&dir).unwrap();
    assert!(a.ereigniskanal() && b.ereigniskanal());
    assert_eq!(a.snapshot().unwrap()[4], 6999);
    assert_eq!(a.refresh().unwrap()[0], 0);
    assert_eq!(b.snapshot().unwrap()[4], 6998);
    assert_eq!(a.reserve(1, 4000, 42, 5000).unwrap()[0], 0);
    assert_ne!(b.reserve(1, 4000, 43, 5000).unwrap()[0], 0);
    assert_eq!(a.release().unwrap()[0], 0);
    assert_eq!(b.reserve(1, 4000, 43, 5000).unwrap()[0], 0);
    b.release().unwrap();
    a.ram_ready(42, 2048).unwrap();
    assert_eq!(b.ram_mib(42).unwrap(), 2048);
    let job = Job {
        bus: 1,
        mib: 50,
        model: 44,
        headroom: 60,
        duration_ms: 50,
        interactive: false,
    };
    let r = a.batch(job, std::num::NonZeroU16::new(8).unwrap()).unwrap();
    assert_eq!((r[0], r[5]), (0, 8));
    a.finish(Duration::from_millis(12)).unwrap();
    assert_eq!(b.bilanz(1).unwrap()[2..4], [3, 2]);
    assert!(a.bilanz(99).is_err());
    assert!(serve(dir.clone(), Vec::new).is_err());
}
#[test]
#[cfg(not(debug_assertions))]
fn warme_zusage() -> std::io::Result<()> {
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };
    use std::time::Instant;
    let dir = std::env::temp_dir().join(format!("warm-{}-{}", std::process::id(), now()));
    let path = dir.clone();
    let free = Arc::new(AtomicU64::new(7000));
    let sensor = free.clone();
    thread::spawn(move || {
        serve(path, move || {
            vec![Card {
                bus: 1,
                free: sensor.load(Ordering::Acquire),
                total: 8192,
                ..Default::default()
            }]
        })
        .unwrap();
    });
    for _ in 0..500 {
        if std::fs::metadata(dir.join("adresse")).is_ok_and(|m| m.len() > 0) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let mut c = Client::connect(&dir)?;
    assert_eq!(c.reserve(1, 1000, 111, 2000)?[0], 0);
    free.store(6000, Ordering::Release);
    assert_eq!(c.occupied()?[0], 0);
    assert_eq!(c.warm()?[0], 0);
    thread::sleep(Duration::from_millis(1020));
    let mut samples = Vec::new();
    for _ in 0..200 {
        let t = Instant::now();
        let reply = c.resume(10)?;
        samples.push(t.elapsed().as_nanos());
        assert_eq!(reply[0], 0);
        assert_eq!(c.warm()?[0], 0);
        thread::sleep(Duration::from_millis(11));
    }
    samples.sort_unstable();
    println!(
        "Warme Zusage · Median {} ns · p99 {} ns",
        samples[99], samples[197]
    );
    c.release()?;
    Ok(())
}
