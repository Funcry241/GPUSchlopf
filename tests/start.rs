//! Ein Projekt startet den Dienst selbst und liest den Grund eines Abbruchs.
use gpuschlopf::{abbruch, now, serve, Abbruch, Card};
use std::{thread, time::Duration};

#[test]
fn startgruende_fuer_projekte() {
    let heim = std::env::temp_dir().join(format!("start-{}-{}", std::process::id(), now()));
    std::fs::create_dir(&heim).unwrap();
    let e = serve(heim.join("ohne-karte"), Vec::new).unwrap_err();
    assert_eq!(abbruch(&e), Some(Abbruch::KeineKarte));
    let dir = heim.join(".gpuschlopf");
    let ort = dir.clone();
    thread::spawn(move || {
        serve(ort, || {
            vec![Card {
                bus: 1,
                free: 24000,
                total: 24576,
                uuid: 1,
                ..Default::default()
            }]
        })
    });
    for _ in 0..500 {
        if std::fs::read(dir.join("adresse")).is_ok_and(|a| !a.is_empty()) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let e = serve(dir.clone(), Vec::new).unwrap_err();
    assert_eq!(abbruch(&e), Some(Abbruch::LaeuftBereits));
    assert_eq!(e.to_string(), "GPUSchlopf läuft bereits");
    // Die Adresse des laufenden Dienstes bleibt unverändert.
    assert!(!std::fs::read(dir.join("adresse")).unwrap().is_empty());
    assert_eq!(abbruch(&std::io::Error::other("Planer beendet")), None);
}
