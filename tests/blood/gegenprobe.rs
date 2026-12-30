// Grenzfälle aus den Blood-Modellen am Blood-Dienst, geladen von tests/tentakel.rs.
// Die simulierte Messung wird von Hand zugestellt. Kein Treiberzugriff.
use super::*;

#[test]
fn sperre_gegen_ausstehende_platzanfrage_mit_neustart() {
    for sperre_zuerst in [true, false] {
        let d = Dir::new();
        let (dienst, beginne, weiter) = gebremst(&d);
        let mut a = line(&d);
        let mut c = line(&d);
        let platz = thread::spawn(move || a.aufruf(BEGIN).unwrap()[0]);
        beginne.recv_timeout(FRIST).unwrap();

        // 21 wartet auf die Karte. Eine andere Arbeitsleitung kann mit 27
        // vor oder nach dem Messergebnis eintreffen.
        if sperre_zuerst {
            assert_eq!(c.aufruf(SEAL).unwrap()[0], 0);
        }
        weiter.send(CARD.free).unwrap();
        assert_eq!(platz.join().unwrap(), if sperre_zuerst { 5 } else { 0 });
        if !sperre_zuerst {
            assert_eq!(c.aufruf(SEAL).unwrap()[0], 5);
        }
        drop(dienst);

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
    // Auch nach Rückkehr des Sensors bleibt die Störung sichtbar. Der Halt
    // greift vor der Schrittprüfung und lässt nur noch den Abbruch zu.
    assert_eq!(ask(&mut b).zustand, "fehler");
    assert_eq!(op(&mut b, 111, START)[0], 4);
    for schritt in [1, 2] {
        let mut anfrage = STEP;
        anfrage[3] = schritt;
        assert_eq!(op(&mut b, 111, anfrage)[0], 4);
    }
    assert_eq!(op(&mut b, 111, END)[0], 1);
    // 26 kann auch ohne Temperatur den Abbruch belegen.
    assert_eq!(measured(&mut b, [26, 7, 9, 0, 111, 0, 0, 0], &bad)[0], 0);
    let s = ask(&mut b);
    assert_eq!((s.auftragsstatus, s.schritt), (Some("abgebrochen"), 1));
    assert_eq!(s.ressourcen_frei, Some(false));
    assert_eq!(s.ergebnis_verfuegbar, Some(false));
}

// Unter Windows kann ein Konsolenbegleiter das bestätigte Baumende verzögern.
// Ausschlaggebend ist der Abgleich im Dienst, nicht die Rückkehr von wait().
fn prozessende_im_fenster(b: &mut Buch, modell: Model, zeit: u64) {
    assert!(b.rechnet(BEGIN[3]));
    drop(modell);
    let frist = Instant::now() + FRIST;
    while b.rechnet(BEGIN[3]) {
        b.platz_abgleichen(zeit).unwrap();
        assert!(
            Instant::now() < frist,
            "Fenster nach Prozessende noch offen"
        );
        thread::yield_now();
    }
}

#[test]
fn prozessende_nach_23_oder_24_schliesst_nur_das_fenster() {
    for start in [None, Some(4), Some(0)] {
        for k in [1, 2] {
            pruefe_prozessende(k, start);
        }
    }
}

fn pruefe_prozessende(k: u64, start: Option<u64>) {
    let d = Dir::new();
    let mut b = d.book();
    let m = reserved(&mut b);
    let mut t = b.tick();
    if k == 2 {
        // Den ersten Schritt mit messbarer Laufzeit abschließen.
        for f in [STEP, START] {
            assert_eq!(b.handle(111, f, &[CARD], t).unwrap()[0], 0);
        }
        let ende = [25, 7, 9, 1, 0, 0, 0, 0];
        assert_eq!(b.handle(111, ende, &[CARD], t + 1).unwrap()[0], 0);
        t += 2;
    }
    let mut schritt = STEP;
    let mut bestaetigen = START;
    schritt[3] = k;
    bestaetigen[3] = k;
    assert_eq!(b.handle(111, schritt, &[CARD], t).unwrap()[0], 0);
    if let Some(code) = start {
        let karte = if code == 4 {
            Card { temp: None, ..CARD }
        } else {
            CARD
        };
        assert_eq!(b.handle(111, bestaetigen, &[karte], t).unwrap()[0], code);
    }
    prozessende_im_fenster(&mut b, m, t);

    // Die Leitung ist noch da. 20 unterscheidet Granted und Running.
    assert_eq!(b.pending(1), BEGIN[4]);
    let s = ask(&mut b);
    let erwartet = if start == Some(0) {
        (Some("unbekannt"), None)
    } else {
        (Some("wartet"), Some(false))
    };
    assert_eq!((s.auftragsstatus, s.ergebnis_verfuegbar), erwartet);
    assert_eq!((s.ressourcen_frei, s.schritt), (Some(false), k));
    for f in [
        schritt,
        [23, 7, 9, k + 1, 1000, 100, 0, 0],
        bestaetigen,
        [25, 7, 9, k, 0, 0, 0, 0],
    ] {
        // Der Sensorverlust sperrt das offene Fenster auch für Folgeaufrufe.
        let code = if start == Some(4) && matches!(f[0], 23 | 24) {
            4
        } else {
            1
        };
        assert_eq!(op(&mut b, 111, f)[0], code, "Schritt {k}, {start:?} {f:?}");
    }
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
    // Auch die Auskunft „unbekannt“ nach 24 ist kein Leitungsverlust.
    assert_eq!(op(&mut b, 333, END)[0], 1);
    assert_eq!(op(&mut b, 111, [26, 7, 9, 0, 111, 0, 0, 0])[0], 0);
    let s = ask(&mut b);
    assert_eq!(
        (s.auftragsstatus, s.ressourcen_frei),
        (Some("abgebrochen"), Some(true))
    );
    assert_eq!(s.ergebnis_verfuegbar, Some(false));
    assert_eq!(b.pending(1), 0);
}

// Beide Clients haben Platz, aber dasselbe Modell darf nur ein Fenster haben.
// Der Identifikator 9 darf bei unterschiedlichen Clients getrennt vorkommen.
fn zwei_clients(b: &mut Buch) -> (Model, Model, Frame) {
    let erster = Model::new();
    let zweiter = Model::new();
    for (id, client, m) in [(111, 7, &erster), (222, 8, &zweiter)] {
        let mut platz = BEGIN;
        platz[1] = client;
        platz[4] = 2000;
        let mut anmelden = m.attach();
        anmelden[1] = client;
        assert_eq!(op(b, id, platz)[0], 0);
        assert_eq!(op(b, id, anmelden)[0], 0);
    }
    let mut warten = STEP;
    warten[1] = 8;
    (erster, zweiter, warten)
}

#[test]
fn zweiter_client_wartet_auf_das_fenster_desselben_modells() {
    for abbruch in [false, true] {
        let d = Dir::new();
        let mut b = d.book();
        let (erster, _zweiter, warten) = zwei_clients(&mut b);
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

#[test]
fn abschluss_26_uebergibt_das_fenster_nur_auf_der_aktiven_leitung() {
    for gestartet in [false, true] {
        for getrennt in [false, true] {
            let d = Dir::new();
            let mut b = d.book();
            let (erster, _zweiter, warten) = zwei_clients(&mut b);
            let t = b.tick();
            assert_eq!(b.handle(111, STEP, &[CARD], t).unwrap()[0], 0);
            if gestartet {
                assert_eq!(b.handle(111, START, &[CARD], t).unwrap()[0], 0);
            }
            assert_eq!(b.handle(222, warten, &[CARD], t).unwrap()[0], 2);
            if getrennt {
                b.handle(111, [0; 8], &[CARD], t).unwrap();
            } else {
                // Selbst mit richtigem Beleg darf eine andere Leitung den
                // noch verbundenen Auftrag nicht abschließen.
                assert_eq!(b.handle(333, END, &[CARD], t).unwrap()[0], 1);
            }
            let leitung = if getrennt { 333 } else { 111 };
            let mut fremd = END;
            fremd[4] = 222;
            assert_eq!(b.handle(leitung, fremd, &[CARD], t).unwrap()[0], 1);
            assert_eq!(b.handle(222, warten, &[CARD], t).unwrap()[0], 2);
            assert_eq!(b.handle(leitung, END, &[CARD], t).unwrap()[0], 0);
            let s = ask(&mut b);
            assert_eq!(
                (s.ergebnis_verfuegbar, s.ressourcen_frei),
                (Some(true), Some(false))
            );
            assert_eq!(b.pending(1), 4000);
            if getrennt {
                // Die Nachmeldung belegt das Ergebnis, nicht das Prozessende.
                assert_eq!(b.handle(222, warten, &[CARD], t).unwrap()[0], 2);
                prozessende_im_fenster(&mut b, erster, t);
                assert_eq!(b.pending(1), 2000);
            }
            assert!(!b.rechnet(BEGIN[3]));
            assert_eq!(b.handle(222, warten, &[CARD], t + 1).unwrap()[0], 0);
            // Eine Wiederholung von 26 darf das neue Fenster nicht schließen.
            assert_eq!(b.handle(leitung, END, &[CARD], t + 1).unwrap()[0], 0);
            assert!(b.rechnet(BEGIN[3]));
        }
    }
}
