//! Gegenproben aus r22 bis r24 am Blood-Dienst mit synthetischen Karten.
use super::*;

const KUEHL: Card = Card {
    temp: Some(60),
    ..CARD
};
const STEP_END: Frame = [25, 7, 9, 1, 0, 0, 0, 0];

#[test]
fn platz_nur_bis_60_grad_auf_der_richtigen_karte() {
    let d = Dir::new();
    let mut b = d.book();
    let warm = Card {
        temp: Some(61),
        ..CARD
    };
    assert_eq!(measured(&mut b, BEGIN, &[warm])[0], 4);
    assert_eq!(b.pending(1), 0);
    let zweite = Card {
        bus: 2,
        uuid: 99,
        load: 95,
        ..KUEHL
    };
    let mut neu = BEGIN;
    neu[2] += 1;
    let r = measured(&mut b, neu, &[warm, zweite]);
    assert_eq!((r[0], r[1], r[5]), (0, 2, 99));
}

#[test]
fn budget_84001_plus_96000_und_wiederanlauf() {
    let d = Dir::new();
    let mut b = d.book();
    let _m = reserved(&mut b);
    let anfrage = [23, 7, 9, 1, 84_001, 84_001, 0, 0];
    for (t, f) in [(1000, anfrage), (1000, START), (85_001, STEP_END)] {
        assert_eq!(b.handle(111, f, &[KUEHL], t).unwrap()[0], 0);
    }

    // Eine Millisekunde über dem Grundbudget. Speicherreserve und Temperatur
    // müssen auch dann für die gesamte Zusatzbuchung ausreichen.
    let zweite = [23, 7, 9, 2, 96_000, 96_000, 0, 0];
    for c in [
        Card { free: 255, ..KUEHL },
        Card {
            free: 1023,
            display: true,
            ..KUEHL
        },
        Card {
            temp: Some(61),
            ..CARD
        },
    ] {
        assert_ne!(b.handle(111, zweite, &[c], 85_001).unwrap()[0], 0);
    }
    let r = b.handle(111, zweite, &[KUEHL], 85_001).unwrap();
    assert_eq!(r[..2], [0, 96_000]);
    let bilanz = [15, 1, 0, 0, 0, 0, 0, 0];
    assert_eq!(b.handle(333, bilanz, &[KUEHL], 85_001).unwrap()[6], 1);
    b.abschiessen();
    let log = fs::read_to_string(d.0.join("zeitbuch")).unwrap();
    assert_eq!(log.lines().last(), Some("T 91 85001 181001"));
    let mut b = d.book();
    let s = ask(&mut b);
    assert_eq!((s.schritt, s.auftragsstatus), (2, Some("unbekannt")));
    assert_eq!(op(&mut b, 222, BEGIN)[0], 5);
}

#[test]
fn konkurrenz_und_obergrenze() {
    for konkurrenz in [false, true] {
        let d = Dir::new();
        let mut b = d.book();
        let _m = reserved(&mut b);
        let mut t = 1000;
        for n in 1..=2 {
            if konkurrenz && n == 2 {
                let andere = [21, 8, 88, 92, 400, 0, 0, 0];
                assert_eq!(b.handle(222, andere, &[KUEHL], t).unwrap()[0], 0);
            }
            let f = [23, 7, 9, n, 210_000, 180_000, 0, 0];
            let r = b.handle(111, f, &[KUEHL], t).unwrap();
            if konkurrenz && n == 2 {
                assert_eq!(r[0], 3);
                break;
            }
            assert_eq!(r[..2], [0, 180_000]);
            let start = [24, 7, 9, n, 0, 0, 0, 0];
            assert_eq!(b.handle(111, start, &[KUEHL], t).unwrap()[0], 0);
            t += 180_000;
            let ende = [25, 7, 9, n, 0, 0, 0, 0];
            assert_eq!(b.handle(111, ende, &[KUEHL], t).unwrap()[0], 0);
        }
        if !konkurrenz {
            let next = [23, 7, 9, 3, 1, 1, 0, 0];
            assert_eq!(b.handle(111, next, &[KUEHL], t).unwrap()[..2], [3, 240_000]);
            assert_eq!(b.handle(111, next, &[KUEHL], 600_999).unwrap()[..2], [3, 1]);
            assert_eq!(b.handle(111, next, &[KUEHL], 601_000).unwrap()[..2], [0, 1]);
        }
    }
}

#[test]
fn alte_sternbuchungen_ueber_360_s_bleiben_angerechnet() {
    let d = Dir::new();
    let alt = (0..19)
        .map(|i| format!("* 91 {} {}\n", i * 20_000, (i + 1) * 20_000))
        .collect::<String>();
    fs::write(d.0.join("zeitbuch"), alt).unwrap();
    let mut b = d.book();
    let _m = reserved(&mut b);
    let f = [23, 7, 9, 1, 1, 1, 0, 0];
    assert_eq!(
        b.handle(111, f, &[KUEHL], 380_000).unwrap()[..2],
        [3, 240_000]
    );
}

#[test]
fn alte_platzaufrufe_umgehen_keinen_aktiven_auftrag() {
    let d = Dir::new();
    let mut b = d.book();
    let m = Model::new();
    assert_eq!(op(&mut b, 111, BEGIN)[0], 0);
    for f in [
        [10, 1, 100, 0, 0, 0, 0, 0],
        [11, u64::from(m.0.id()), 0, 0, 0, 0, 0, 0],
        [14, 0, 0, 0, 0, 0, 0, 0],
    ] {
        assert_eq!(op(&mut b, 111, f)[0], 1);
    }
    assert_eq!(op(&mut b, 111, m.attach())[0], 0);
    assert_eq!(op(&mut b, 111, [12, 91, 1000, 100, 0, 0, 0, 0])[0], 1);
    assert_eq!(op(&mut b, 111, STEP)[0], 0);
    assert_eq!(op(&mut b, 111, [13, 0, 0, 0, 0, 0, 0, 0])[0], 1);
    assert!(b.rechnet(91));
}

#[test]
fn trennung_und_baumende_in_beiden_reihenfolgen() {
    for baum_zuerst in [true, false] {
        let d = Dir::new();
        let mut b = d.book();
        let m = active(&mut b);
        assert_eq!(op(&mut b, 111, STEP_END)[0], 0);
        if !baum_zuerst {
            op(&mut b, 111, [0; 8]);
            assert_eq!(ask(&mut b).ressourcen_frei, Some(false));
        }
        drop(m);
        let frist = Instant::now() + FRIST;
        while !b.baum_leer(111) {
            assert!(Instant::now() < frist);
            thread::sleep(Duration::from_millis(5));
        }
        // Der Wächter meldet das Ende genau einmal, auch wenn 14 durch
        // den aktiven Auftrag abgewiesen wird. Kein zusätzlicher Abgleich.
        let r = op(&mut b, 111, [14, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(r[0], u64::from(baum_zuerst));
        if baum_zuerst {
            op(&mut b, 111, [0; 8]);
        }
        assert_eq!(op(&mut b, 222, QUERY), [0, 4, 6, 5000, 6, 1, 2, 1]);
        assert_eq!(b.pending(1), 0);
        assert_eq!(op(&mut b, 222, [26, 7, 9, 0, 111, 0, 0, 0]), [0; 8]);
        assert_eq!(op(&mut b, 222, QUERY), [0, 1, 1, 5000, 5, 1, 0, 1]);
    }
}

#[test]
fn statusleitung_sperrt_bis_zum_abbruch() {
    for temp in [None, Some(70)] {
        let d = Dir::new();
        let device = Arc::new(Mutex::new(KUEHL));
        let sensor = device.clone();
        let _dienst = Dienst::neu(&d.0, move || vec![*sensor.lock().unwrap()]);
        let mut l = line(&d);
        let mut q = Statusleitung::verbinden(&d.0).unwrap();
        let m = Model::new();
        for f in [BEGIN, m.attach(), STEP] {
            assert_eq!(l.aufruf(f).unwrap()[0], 0);
        }
        device.lock().unwrap().temp = Some(69);
        assert_eq!(l.aufruf(START).unwrap()[0], 0);
        assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "laeuft");
        device.lock().unwrap().temp = temp;
        assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "fehler");
        *device.lock().unwrap() = KUEHL;
        assert_eq!(q.status_v1(7, Some(9)).unwrap().zustand, "fehler");
        assert_eq!(l.aufruf(STEP_END).unwrap()[0], 0);
        assert_eq!(l.aufruf([23, 7, 9, 2, 1, 1, 0, 0]).unwrap()[0], 4);
        let mut ende = END;
        ende[4] = l.sitzung;
        assert_eq!(l.aufruf(ende).unwrap()[0], 1);
        ende[3] = 0;
        assert_eq!(l.aufruf(ende).unwrap()[0], 0);
        assert_eq!(
            q.status_v1(7, Some(9)).unwrap().ressourcen_frei,
            Some(false)
        );
    }
}

#[test]
fn verspaetete_messung_gibt_keinen_platz() {
    let d = Dir::new();
    let (_dienst, beginne, weiter) = gebremst(&d);
    let mut a = line(&d);
    let start = thread::spawn(move || a.aufruf(BEGIN).unwrap());
    beginne.recv_timeout(FRIST).unwrap();
    thread::sleep(Duration::from_millis(260));
    weiter.send(CARD.free).unwrap();
    assert_eq!(start.join().unwrap()[0], 4);
}
