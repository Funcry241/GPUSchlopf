//! Nur Zähler und letzte Ablehnung seit Dienststart. Keine Prozess- oder Modelldaten.
use super::{Client, Frame};
use std::io;

#[derive(Default)]
pub(crate) struct Diagnose {
    werte: Frame,
}

pub(crate) const KEIN_PROZESS: u64 = 5;
pub(crate) const KIND: u64 = 6;
pub(crate) const BAUM: u64 = 7;
pub(crate) const KONFLIKT: u64 = 8;
pub(crate) const INAKTIV: u64 = 9;

impl Diagnose {
    pub fn stand(&self) -> Frame {
        self.werte
    }
    pub fn buchen(&mut self, op: u64, status: u64) {
        if status == 0 {
            let n = &mut self.werte[(op - 9) as usize];
            *n = n.saturating_add(1);
        } else {
            self.werte[5] = self.werte[5].saturating_add(1);
            self.werte[6] = op;
            self.werte[7] = status;
        }
    }
}

fn anzeige([_, platz, pid, zeit, ende, anzahl, op, grund]: Frame) -> String {
    let mut s=format!("Modellprozesse gesamt · Bestätigte Speicherplätze {platz} · {pid} Anmeldungen · {zeit} Rechenzusagen · {ende} Abschlüsse · {anzahl} Ablehnungen");
    if anzahl != 0 {
        let phase = match op {
            10 => "Speicherplatz",
            11 => "Prozessanmeldung",
            12 => "Rechenzeit",
            13 => "Abschluss",
            _ => "unbekannter Schritt",
        };
        let warum = match grund {
            2 => "belegt",
            3 => "Zeitbudget",
            4 => "Vorrang oder Karte nicht verfügbar",
            KEIN_PROZESS => "Prozess beendet oder Startzeit nicht lesbar",
            KIND => "laufender Kindprozess außerhalb des überwachten Windows-Jobs",
            BAUM => "Prozessüberwachung konnte nicht eingerichtet werden",
            KONFLIKT => "Prozess bereits zugeordnet oder vorheriger Auftrag aktiv",
            INAKTIV => "kein aktiver Modellprozess oder Zeitfenster bereits offen",
            _ => "ungültige Anfrage oder fehlender Platz",
        };
        s.push_str(&format!(
            "\nLetzte Ablehnung seit Dienststart · {phase} · {warum}"
        ));
    }
    s
}
impl Client {
    /// Eine Abfrage für alle Karten. Ältere Dienste lehnen die Erweiterung ab.
    pub fn modelldiagnose(&mut self) -> io::Result<Option<String>> {
        Ok(self.modellzaehler()?.map(anzeige))
    }

    /// Rohwerte von Aufruf 16 für die Differenz am selben Beobachter.
    pub fn modellzaehler(&mut self) -> io::Result<Option<Frame>> {
        let r = self.call([16, 0, 0, 0, 0, 0, 0, 0])?;
        Ok((r[0] == 0).then_some(r))
    }
}
#[test]
fn ablehnung_bleibt_bis_zur_naechsten_sichtbar() {
    let mut d = Diagnose::default();
    assert!(!anzeige(d.stand()).contains("Letzte"));
    d.buchen(11, KIND);
    for op in 10..=13 {
        d.buchen(op, 0);
    }
    assert_eq!(d.stand(), [0, 1, 1, 1, 1, 1, 11, KIND]);
    assert!(anzeige(d.stand()).contains("Kindprozess"));
    d.buchen(12, 3);
    assert!(anzeige(d.stand()).contains("Rechenzeit · Zeitbudget"));
    assert_eq!(d.stand()[5], 2);
}
