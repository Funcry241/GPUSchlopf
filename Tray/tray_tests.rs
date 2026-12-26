#[test]
fn tray_start_work_end_and_exit() {
    let d = Dir::new();
    let core = service(&d);
    let mut l = line(&core, 111);
    let m = Model::new();
    {
        let c = core.lock().unwrap();
        assert_eq!(c.book.tray_state(&[CARD]), 1);
        assert_eq!(c.book.tray_state(&[]), 4);
        assert_eq!(
            c.book.tray_state(&[Card {
                temp: Some(70),
                ..CARD
            }]),
            3
        );
    }
    for (f, want) in [(BEGIN, 3), (m.attach(), 3), (STEP, 3), (START, 2), (END, 3)] {
        assert_eq!(l.aufruf(f).unwrap()[0], 0);
        let mut c = core.lock().unwrap();
        assert_eq!(c.book.tray_state(&[CARD]), want);
        assert!(!crate::tray::stop(&mut c, 0));
        if want == 2 {
            assert_eq!(c.book.tray_state(&[Card { uuid: 5, ..CARD }]), 4);
            assert_eq!(c.book.tray_state(&[Card { temp: None, ..CARD }]), 4);
        }
    }
    drop(m);
    let until = Instant::now() + FRIST;
    while core.lock().unwrap().book.tray_busy() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(5));
    }
    let mut c = core.lock().unwrap();
    assert_eq!(c.book.tray_state(&[CARD]), 1);
    assert!(!crate::tray::stop(&mut c, 1));
    assert!(crate::tray::stop(&mut c, 0));
    let (ack, _) = mpsc::sync_channel(1);
    assert!(c.request(555, BEGIN, &ack).is_err());
}
#[test]
fn tray_pending_blocks_stop() {
    let d = Dir::new();
    let core = service(&d);
    let mut c = core.lock().unwrap();
    let (ack, _) = mpsc::sync_channel(1);
    c.pending.push((111, BEGIN, ack));
    assert!(!crate::tray::stop(&mut c, 0));
    assert!(!c.failed);
}
#[test]
fn tray_telemetry_display() {
    let d = Dir::new();
    let core = service(&d);
    let mut c = core.lock().unwrap();
    let cards = [
        CARD,
        Card {
            bus: 2,
            uuid: 13,
            temp: None,
            total: 0,
            ..CARD
        },
    ];
    assert_eq!(
        crate::tray::format_view(&c, &cards, 42),
        "S1 42|47 °C · 1192 / 8192 MiB · PCI 00000001|– °C · – · PCI 00000002"
    );
    assert!(crate::tray::format_view(&c, &[], 0).starts_with("S4 0|"));
    c.failed = true;
    assert!(crate::tray::format_view(&c, &cards, 42).starts_with("S4 "));
}
