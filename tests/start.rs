//! Ein Projekt startet den Dienst selbst und liest den Grund eines Abbruchs.
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::Card;

#[test]
fn startgruende_fuer_projekte() {
    let heim = ordner("start");
    let (code, text) = abbruch(&heim.join("ohne-karte"));
    assert_eq!((code, text.as_str()), (Some(2), "1 bis 10 Karten erwartet"));
    // Eine Datei an der Stelle des Ordners.
    std::fs::write(heim.join("datei"), []).unwrap();
    assert_eq!(abbruch(&heim.join("datei")).0, Some(4));
    let dir = heim.join(".gpuschlopf");
    let d = Dienst::neu(&dir, || {
        vec![Card {
            bus: 1,
            free: 24000,
            total: 24576,
            uuid: 1,
            ..Default::default()
        }]
    });
    let adresse = std::fs::read(dir.join("adresse")).unwrap();
    assert_eq!(
        abbruch(&dir),
        (Some(3), "GpuSchlopf läuft bereits".to_owned())
    );
    // Die Adresse des laufenden Dienstes bleibt unverändert.
    assert_eq!(std::fs::read(dir.join("adresse")).unwrap(), adresse);
    drop(d);
    let _ = std::fs::remove_dir_all(heim);
}
