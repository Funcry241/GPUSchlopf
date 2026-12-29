use depot_journal::{Journal, NachrichtBeleg};
use depot_kern::Zeitpunkt;
use std::{path::Path, time::{SystemTime, UNIX_EPOCH}};
fn main() {
    let path = Path::new("daten/journal.txt");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let z = Zeitpunkt::aus_sekunden(now as i64).unwrap();
    // Same source identifier as the upstream test fixture. No external article.
    let msg = "SYNTHETISCHER TEST 798 - keine echte Nachricht: Ein fiktiver Betrieb testet einen neuen Solarspeicher. | https://example.invalid/test798";
    let n = NachrichtBeleg::neu("tagesschau", z, msg.as_bytes(), z, msg).unwrap();
    Journal::einrichten(path).expect("Journal nicht neu anlegbar");
    {
        let mut j = Journal::oeffnen(path).expect("Journal nicht lesbar");
        assert!(j.belege_nachricht(&n).expect("Testbeleg nicht speicherbar"));
    }
    let j = Journal::oeffnen(path).expect("Nachpruefung fehlgeschlagen");
    assert_eq!(j.stand().nachrichten().len(), 1);
    println!("Genau ein synthetischer Testbeleg gelesen.");
}
