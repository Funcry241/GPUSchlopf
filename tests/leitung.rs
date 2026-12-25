//! Echter Dienst und die Leitung, wie DepotSchlopf sie verwendet. Simulierte Karte.
use gpuschlopf::{
    leitung::{Absage, Platz},
    now, serve, Card, Client,
};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const S: fn(u64) -> Duration = Duration::from_secs;

fn dienst(heim: &Path) -> PathBuf {
    let dir = heim.join(".gpuschlopf");
    let ort = dir.clone();
    thread::spawn(move || {
        serve(ort, || {
            vec![Card {
                bus: 1,
                free: 24000,
                total: 24576,
                uuid: 0x12345678_1234_1234_1234_123456789abc,
                ..Default::default()
            }]
        })
    });
    for _ in 0..500 {
        if std::fs::read(dir.join("adresse")).is_ok_and(|a| !a.is_empty()) {
            return dir;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("Dienst startet nicht")
}
#[cfg(windows)]
fn anfragen(heim: &Path, mib: &[u64]) -> Result<Platz, Absage> {
    Platz::anfragen(heim, mib)
}
#[cfg(target_os = "linux")]
fn anfragen(heim: &Path, mib: &[u64]) -> Result<Platz, Absage> {
    use std::os::{linux::net::SocketAddrExt, unix::net};
    let name = std::fs::read(heim.join(".gpuschlopf/adresse")).unwrap();
    let ziel = net::SocketAddr::from_abstract_name(name).unwrap();
    Platz::ueber(net::UnixStream::connect_addr(&ziel).unwrap(), mib, 0, 0, 0)
}

#[test]
fn lauf_absturz_und_fehlender_dienst() {
    let heim = std::env::temp_dir().join(format!("leitung-{}-{}", std::process::id(), now()));
    std::fs::create_dir(&heim).unwrap();
    assert!(matches!(Platz::anfragen(&heim, &[1]), Err(Absage::Fehlt)));
    let dir = dienst(&heim);
    let prozess = || {
        Command::new(if cfg!(windows) { "findstr" } else { "cat" })
            .args(cfg!(windows).then_some("x"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };

    // Regulärer Lauf.
    let mut p = anfragen(&heim, &[20480, 7168]).unwrap();
    assert_eq!(p.karte, "GPU-12345678-1234-1234-1234-123456789abc");
    assert_eq!(p.wahl, 0);
    assert_eq!(p.rechnen(5, S(92), S(10)), Err(Absage::Ungueltig));
    let mut bilanz = Client::connect(&dir).unwrap();
    let meldung = bilanz.modelldiagnose().unwrap().unwrap();
    assert!(meldung.contains("Bestätigte Speicherplätze 1"));
    assert!(meldung.contains("0 Rechenzusagen"));
    assert!(meldung.contains("kein aktiver Modellprozess"));
    assert_eq!(bilanz.modelldiagnose().unwrap().unwrap(), meldung);
    let mut k = prozess();
    p.besitzer(k.id()).unwrap();
    assert_eq!(p.rechnen(5, S(92), S(10)), Ok(S(92)));
    thread::sleep(Duration::from_millis(5));
    assert!(p.fertig().unwrap() < S(5));
    // Ohne Rückbuchung blieben hier nur 88 s.
    assert_eq!(p.rechnen(5, S(92), S(92)), Ok(S(92)));
    p.fertig().unwrap();
    let mut alt = Client::connect(&dir).unwrap();
    assert_ne!(alt.reserve(1, 9000, 6, 9000).unwrap()[0], 0);
    k.kill().unwrap();
    k.wait().unwrap();
    drop(p);
    leer(&alt);
    assert_eq!(alt.reserve(1, 9000, 6, 9000).unwrap()[0], 0);
    alt.release().unwrap();

    // Client weg, Modellprozess lebt: Der Speicher bleibt vergeben, bis er endet.
    let mut p = anfragen(&heim, &[20480]).unwrap();
    let mut k = prozess();
    p.besitzer(k.id()).unwrap();
    p.rechnen(5, S(92), S(1)).unwrap();
    drop(p);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(anfragen(&heim, &[20480]).err(), Some(Absage::Belegt));
    k.kill().unwrap();
    k.wait().unwrap();
    leer(&alt);
    anfragen(&heim, &[20480]).unwrap();
}

/// Das Lagebild ändert sich ohne neue Anfrage, der Dienst wartet auf das Ereignis.
fn leer(c: &Client) {
    let t = Instant::now();
    while c.snapshot().unwrap()[7] != 0 {
        assert!(t.elapsed() < S(5), "Prozessende nicht bemerkt");
        thread::sleep(Duration::from_millis(5));
    }
}

/// Aufwand je Analyseschritt. Zahlen nur mit benanntem Rechner vergleichen.
#[test]
#[ignore = "Messung"]
fn aufwand() {
    let heim = std::env::temp_dir().join(format!("aufwand-{}-{}", std::process::id(), now()));
    std::fs::create_dir(&heim).unwrap();
    dienst(&heim);
    let mut p = anfragen(&heim, &[20480]).unwrap();
    p.besitzer(std::process::id()).unwrap();
    let mut us: Vec<_> = (1..=2000)
        .map(|n| {
            let t = Instant::now();
            p.rechnen(n, S(92), S(10)).unwrap();
            p.fertig().unwrap();
            t.elapsed().as_micros()
        })
        .collect();
    us.sort_unstable();
    println!(
        "Zusage und Abschluss je Schritt: Median {} µs, 99 % {} µs",
        us[999], us[1979]
    );
    let mut us: Vec<_> = (0..200)
        .map(|_| {
            let t = Instant::now();
            drop(anfragen(&heim, &[100]).unwrap());
            t.elapsed().as_micros()
        })
        .collect();
    us.sort_unstable();
    println!(
        "Verbinden und Platz: Median {} µs, 99 % {} µs",
        us[99], us[197]
    );
}
