//! Echter Dienst und die Leitung, wie DepotSchlopf sie verwendet. Simulierte Karte.
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::{
    leitung::{Absage, Platz},
    Card, Client,
};
use std::{
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const S: fn(u64) -> Duration = Duration::from_secs;

fn dienst(heim: &Path) -> (PathBuf, Dienst) {
    let dir = heim.join(".gpuschlopf");
    let d = Dienst::neu(&dir, || {
        vec![Card {
            bus: 1,
            free: 24000,
            total: 24576,
            uuid: 0x12345678_1234_1234_1234_123456789abc,
            ..Default::default()
        }]
    });
    (dir, d)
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
    let heim = ordner("leitung");
    assert!(matches!(Platz::anfragen(&heim, &[1]), Err(Absage::Fehlt)));
    // Eine unbrauchbare Adresse belegt keinen fehlenden Dienst.
    let ort = heim.join(".gpuschlopf");
    std::fs::create_dir_all(&ort).unwrap();
    std::fs::write(ort.join("adresse"), r"..\fremd").unwrap();
    assert!(matches!(
        Platz::anfragen(&heim, &[1]),
        Err(Absage::Ungueltig)
    ));
    std::fs::remove_file(ort.join("adresse")).unwrap();
    let (dir, _dienst) = dienst(&heim);

    // Regulärer Lauf.
    let mut p = anfragen(&heim, &[20480, 7168]).unwrap();
    assert_eq!(p.karte, "GPU-12345678-1234-1234-1234-123456789abc");
    assert_eq!(p.wahl, 0);
    assert_eq!(p.rechnen(5, S(92), S(10)), Err(Absage::Ungueltig));
    let mut k = modellprozess();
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
    let mut k = modellprozess();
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
    while lage(c)[7] != 0 {
        assert!(t.elapsed() < S(5), "Prozessende nicht bemerkt");
        thread::sleep(Duration::from_millis(5));
    }
}
