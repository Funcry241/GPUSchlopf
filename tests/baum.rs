#![cfg(windows)]
use gpuschlopf::{
    leitung::{Absage, Platz},
    now, serve, Card, Client,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

fn warten(mut bereit: impl FnMut() -> bool) {
    let t = Instant::now();
    while !bereit() {
        assert!(t.elapsed() < Duration::from_secs(12));
        thread::sleep(Duration::from_millis(5));
    }
}
fn start(dir: &Path, rolle: &str) -> Child {
    use std::os::windows::process::CommandExt;
    Command::new(std::env::current_exe().unwrap())
        .creation_flags(0x0800_0000)
        .args(["--exact", "helfer", "--nocapture"])
        .env("GPU_BAUM_DIR", dir)
        .env("GPU_BAUM_ROLLE", rolle)
        .spawn()
        .unwrap()
}
#[test]
fn helfer() {
    let Some(dir) = std::env::var_os("GPU_BAUM_DIR") else {
        return;
    };
    let d = PathBuf::from(dir);
    if std::env::var("GPU_BAUM_ROLLE").unwrap() == "server" {
        warten(|| d.join("start").exists());
        let mut kind = start(&d, "kind");
        kind.wait().unwrap();
    } else {
        fs::write(d.join("lebt"), []).unwrap();
        warten(|| d.join("ende").exists());
    }
}
#[test]
fn kind_haelt_platz_und_vorhandenes_kind_verhindert_zusage() {
    let d = std::env::temp_dir().join(format!("baum-{}-{}", std::process::id(), now()));
    let dir = d.join(".gpuschlopf");
    let ort = dir.clone();
    thread::spawn(move || {
        serve(ort, || {
            vec![Card {
                bus: 1,
                uuid: 7,
                total: 24576,
                free: 24000,
                ..Default::default()
            }]
        })
    });
    warten(|| fs::read(dir.join("adresse")).is_ok_and(|v| !v.is_empty()));
    let mut c = Client::connect(&dir).unwrap();
    for vorher in [false, true] {
        let mut p = Platz::anfragen(&d, &[20480]).unwrap();
        let mut server = start(&d, "server");
        thread::sleep(Duration::from_millis(300));
        if !vorher {
            assert_eq!(
                p.rechnen(5, Duration::from_secs(92), Duration::from_secs(10)),
                Err(Absage::Ungueltig)
            );
            let meldung = c.modelldiagnose().unwrap().unwrap();
            assert!(meldung.contains("Bestätigte Speicherplätze 1"));
            assert!(meldung.contains("0 Rechenzusagen"));
            assert!(meldung.contains("kein aktiver Modellprozess"));
            assert_eq!(c.modelldiagnose().unwrap().unwrap(), meldung);
            p.besitzer(server.id()).unwrap();
            p.rechnen(7, Duration::from_secs(92), Duration::from_secs(1))
                .unwrap();
        }
        fs::write(d.join("start"), []).unwrap();
        warten(|| d.join("lebt").exists());
        if vorher {
            assert_eq!(p.besitzer(server.id()), Err(Absage::Ungueltig));
            assert!(c.modelldiagnose().unwrap().unwrap().contains("Kindprozess"));
        }
        server.kill().unwrap();
        server.wait().unwrap();
        if !vorher {
            p.fertig().unwrap();
            assert_eq!(
                p.rechnen(8, Duration::from_secs(10), Duration::from_secs(1)),
                Err(Absage::Ungueltig)
            );
        }
        drop(p);
        if !vorher {
            thread::sleep(Duration::from_millis(300));
            assert_eq!(Platz::anfragen(&d, &[20480]).err(), Some(Absage::Belegt));
            assert_eq!(c.snapshot().unwrap()[7], 20480);
        }
        fs::write(d.join("ende"), []).unwrap();
        warten(|| c.snapshot().unwrap()[7] == 0);
        if !vorher {
            for name in ["start", "lebt", "ende"] {
                fs::remove_file(d.join(name)).unwrap();
            }
        }
    }
}
