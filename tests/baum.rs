#![cfg(windows)]
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::{
    leitung::{Absage, Platz},
    Card, Client,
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
    Command::new(std::env::current_exe().unwrap())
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
    let d = ordner("baum");
    let dir = d.join(".gpuschlopf");
    let _dienst = Dienst::neu(&dir, || {
        vec![Card {
            bus: 1,
            uuid: 7,
            total: 24576,
            free: 24000,
            ..Default::default()
        }]
    });
    let mut c = Client::connect(&dir).unwrap();
    for vorher in [false, true] {
        let mut p = Platz::anfragen(&d, &[20480]).unwrap();
        let mut server = start(&d, "server");
        if !vorher {
            p.besitzer(server.id()).unwrap();
            p.rechnen(7, Duration::from_secs(92), Duration::from_secs(1))
                .unwrap();
        }
        fs::write(d.join("start"), []).unwrap();
        warten(|| d.join("lebt").exists());
        if vorher {
            assert_eq!(p.besitzer(server.id()), Err(Absage::Ungueltig));
            assert_eq!(c.modelldiagnose().unwrap().unwrap()[6..], [11, 6]);
        }
        server.kill().unwrap();
        server.wait().unwrap();
        drop(p);
        if !vorher {
            thread::sleep(Duration::from_millis(300));
            assert_eq!(Platz::anfragen(&d, &[20480]).err(), Some(Absage::Belegt));
            assert_eq!(lage(&c)[7], 20480);
        }
        fs::write(d.join("ende"), []).unwrap();
        warten(|| lage(&c)[7] == 0);
        if !vorher {
            for name in ["start", "lebt", "ende"] {
                fs::remove_file(d.join(name)).unwrap();
            }
        }
    }
}
/// Ollama bekommt ohne eigenes Fenster einen Konsolenbegleiter (conhost.exe) als
/// Kind außerhalb des Jobs. Er verhindert die Anmeldung nicht.
#[test]
fn konsolenbegleiter_verhindert_anmeldung_nicht() {
    use std::os::windows::process::CommandExt;
    let d = ordner("konsole");
    let _dienst = Dienst::neu(&d.join(".gpuschlopf"), || {
        vec![Card {
            bus: 1,
            uuid: 7,
            total: 24576,
            free: 24000,
            ..Default::default()
        }]
    });
    let mut p = Platz::anfragen(&d, &[20480]).unwrap();
    let mut k = Command::new("findstr")
        .arg("x")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    p.besitzer(k.id()).unwrap();
    p.rechnen(7, Duration::from_secs(20), Duration::from_secs(1))
        .unwrap();
    k.kill().unwrap();
    k.wait().unwrap();
}
