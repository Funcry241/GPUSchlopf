#![cfg(windows)]
use gpuschlopf::*;
use std::{thread, time::Duration};
#[test]
fn gemeinsames_lagebild() {
    let dir = std::env::temp_dir().join(format!("gpu-test-{}-{}", std::process::id(), now()));
    let path = dir.clone();
    thread::spawn(move || {
        let mut n = 0;
        serve(path, move || {
            n += 1;
            vec![Card {
                bus: 1,
                free: 7000 - n,
                total: 8192,
                ..Card::default()
            }]
        })
        .unwrap();
    });
    for _ in 0..200 {
        if dir.join("adresse").exists() && std::fs::metadata(dir.join("adresse")).unwrap().len() > 0
        {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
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
    assert!(serve(dir.clone(), Vec::new).is_err());
}
