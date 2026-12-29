// Wird ausschließlich in der temporären Testkopie im Modul tentakel::tests geladen.
// Die simulierte Messung wird von Hand zugestellt. Kein Treiberzugriff.
use super::*;

fn test_core(d: &Dir, sensor: mpsc::SyncSender<()>) -> Core {
    Core {
        sensor,
        book: d.book(),
        map: MmapMut::map_anon(SIZE).unwrap(),
        cards: vec![CARD],
        stamp: now(),
        voraus: false,
        sampled: None,
        pending: Vec::new(),
        failed: false,
    }
}

#[test]
fn sperre_gegen_ausstehende_platzanfrage_mit_neustart() {
    for sperre_zuerst in [true, false] {
        let d = Dir::new();
        let (sensor, messung) = mpsc::sync_channel(1);
        let mut c = test_core(&d, sensor);
        let (ack, antwort) = mpsc::sync_channel(1);
        assert_eq!(ask(&mut c.book).auftragsstatus, Some("unbekannt"));
        assert_eq!(c.request(111, BEGIN, &ack).unwrap(), None);
        messung.try_recv().unwrap();

        // 21 wartet auf die Karte. Eine andere Arbeitsleitung kann mit 27
        // vor oder nach dem Messergebnis eintreffen, unabhängig vom Threadplan.
        let sperre = |c: &mut Core| c.request(222, SEAL, &ack).unwrap().unwrap()[0];
        if sperre_zuerst {
            assert_eq!(sperre(&mut c), 0);
        }
        c.measured(now(), Instant::now(), vec![CARD]).unwrap();
        if !sperre_zuerst {
            assert_eq!(sperre(&mut c), 5);
        }
        let code = antwort.try_recv().unwrap()[0];
        let status = ask(&mut c.book).auftragsstatus;
        if sperre_zuerst {
            assert_eq!(
                (code, status, c.book.pending(1)),
                (5, Some("nicht_angenommen"), 0)
            );
        } else {
            assert_eq!((code, status, c.book.pending(1)), (0, Some("wartet"), 6000));
        }
        drop(c);

        // Vor dem ersten Zeitfenster verfällt beim Neustart nur der Platz.
        let mut b = d.book();
        let erwartet = if sperre_zuerst {
            "nicht_angenommen"
        } else {
            "abgebrochen"
        };
        assert_eq!(ask(&mut b).auftragsstatus, Some(erwartet));
        assert_eq!(op(&mut b, 333, BEGIN)[0], 5);
        assert_eq!(op(&mut b, 444, SEAL)[0], 5);
        assert_eq!(b.pending(1), 0);
    }
}

#[test]
fn sensorausfall_vor_startbestaetigung_erfordert_abschluss() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    assert_eq!(op(&mut b, 111, STEP)[0], 0);
    let bad = [Card { temp: None, ..CARD }];
    assert_eq!(measured(&mut b, START, &bad)[0], 4);
    // Ohne bestätigten Start schließt 25 das bewilligte Fenster nicht.
    assert_eq!(measured(&mut b, [25, 7, 9, 1, 0, 0, 0, 0], &bad)[0], 1);
    // Auch mit gültigen Messwerten darf weder Schritt 1 noch Schritt 2 beginnen.
    for schritt in [1, 2] {
        let mut anfrage = STEP;
        anfrage[3] = schritt;
        assert_eq!(op(&mut b, 111, anfrage)[0], 1);
    }
    // 26 kann auch ohne Temperatur den Abbruch belegen.
    assert_eq!(measured(&mut b, [26, 7, 9, 0, 111, 0, 0, 0], &bad)[0], 0);
    let s = ask(&mut b);
    assert_eq!((s.auftragsstatus, s.schritt), (Some("abgebrochen"), 1));
    assert_eq!(s.ressourcen_frei, Some(false));
    assert_eq!(s.ergebnis_verfuegbar, Some(false));
}

// Beide Clients haben Platz, aber dasselbe Modell darf nur ein Fenster haben.
// Der Identifikator 9 darf bei unterschiedlichen Clients getrennt vorkommen.
#[test]
fn zweiter_client_wartet_auf_das_fenster_desselben_modells() {
    for abbruch in [false, true] {
        let d = Dir::new();
        let mut b = d.book();
        let erster = Model::new();
        let zweiter = Model::new();
        for (id, client, m) in [(111, 7, &erster), (222, 8, &zweiter)] {
            let mut platz = BEGIN;
            platz[1] = client;
            platz[4] = 2000;
            let mut anmelden = m.attach();
            anmelden[1] = client;
            assert_eq!(op(&mut b, id, platz)[0], 0);
            assert_eq!(op(&mut b, id, anmelden)[0], 0);
        }
        let mut warten = STEP;
        warten[1] = 8;
        // Freigabe und Ablauf mit vorgegebenen Zeitpunkten auseinanderhalten.
        let t = b.tick();
        let zusage = b.handle(111, STEP, &[CARD], t).unwrap();
        assert_eq!(zusage[0], 0);
        assert_eq!(b.handle(111, START, &[CARD], t).unwrap()[0], 0);
        assert_eq!(b.handle(222, warten, &[CARD], t).unwrap()[0], 2);
        let danach = t + zusage[1] + 1;
        assert_eq!(b.handle(222, warten, &[CARD], danach).unwrap()[0], 2);
        if abbruch {
            b.handle(111, [0; 8], &[CARD], danach).unwrap();
            assert_eq!(b.handle(222, warten, &[CARD], danach).unwrap()[0], 2);
            drop(erster);
            let frist = Instant::now() + FRIST;
            while b.pending(1) > 2000 {
                b.handle(111, [14, 0, 0, 0, 0, 0, 0, 0], &[CARD], danach)
                    .unwrap();
                assert!(Instant::now() < frist);
                thread::yield_now();
            }
            let s = ask(&mut b);
            assert_eq!(s.ressourcen_frei, Some(true));
            assert_eq!(s.auftragsstatus, Some("unbekannt"));
            assert_eq!(s.ergebnis_verfuegbar, None);
            assert_eq!(op(&mut b, 333, SEAL)[0], 5);
        } else {
            let ende = [25, 7, 9, 1, 0, 0, 0, 0];
            assert_eq!(b.handle(111, ende, &[CARD], danach).unwrap()[0], 0);
        }
        // Die Absage für 8 hat Schritt 1 nicht verbraucht.
        assert_eq!(b.handle(222, warten, &[CARD], danach + 1).unwrap()[0], 0);
    }
}
