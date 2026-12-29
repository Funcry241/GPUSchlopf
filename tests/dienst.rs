//! Protokoll 3 über die echte Leitung.
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::*;
use std::time::Duration;
#[test]
fn gemeinsames_lagebild() {
    let dir = ordner("gpu-test");
    let mut n = 0;
    let _dienst = Dienst::neu(&dir, move || {
        n += 1;
        vec![Card {
            bus: 1,
            free: 7000 - n,
            total: 8192,
            ..Card::default()
        }]
    });
    let mut a = Client::connect(&dir).unwrap();
    let mut b = Client::connect(&dir).unwrap();
    assert_eq!(a.snapshot().unwrap()[4], 6999);
    assert_eq!(a.refresh().unwrap()[0], 0);
    assert_eq!(b.snapshot().unwrap()[4], 6998);
    assert_eq!(a.reserve(1, 4000, 42, 5000).unwrap()[0], 0);
    assert_ne!(b.reserve(1, 4000, 43, 5000).unwrap()[0], 0);
    assert_eq!(a.release().unwrap()[0], 0);
    assert_eq!(b.reserve(1, 4000, 43, 5000).unwrap()[0], 0);
    b.release().unwrap();
    a.ram_ready(42, 2048).unwrap();
    assert_eq!(b.ram_mib(42).unwrap(), 2048);
    let job = Job {
        bus: 1,
        mib: 50,
        model: 44,
        headroom: 60,
        duration_ms: 50,
        interactive: false,
    };
    let r = a.batch(job, std::num::NonZeroU16::new(8).unwrap()).unwrap();
    assert_eq!((r[0], r[5]), (0, 8));
    a.finish(Duration::from_millis(12)).unwrap();
    assert_eq!(b.bilanz(1).unwrap()[2..4], [3, 2]);
    assert!(a.bilanz(99).is_err());
}
