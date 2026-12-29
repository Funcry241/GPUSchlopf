//! Protokoll 3 am Buch des Blood-Dienstes: Zusagen, Journale, Wiederanlauf.
mod gemeinsam;
use gemeinsam::*;
use gpuschlopf::Card;
use std::{fs, io, io::Write};

struct Prozess(std::process::Child);
impl Drop for Prozess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
fn absturz_und_neustart() -> io::Result<()> {
    let dir = ordner("buch");
    let a = acquire(&dir, 1)?;
    let b = acquire(&dir, 2)?;
    let mut book = Buch::open(&dir)?;
    let mut cards = [Card {
        bus: 1,
        free: 7000,
        total: 8192,
        ..Default::default()
    }];
    let f = [2, 1, 4000, 42, 5000, 100, 0, 0];
    assert_eq!(book.handle(1, f, &cards, 1)?[0], 0);
    assert_ne!(book.handle(2, f, &cards, 1)?[0], 0);
    cards[0].free = 3000;
    for op in [3, 4] {
        let mut q = [0; 8];
        q[0] = op;
        assert_eq!(book.handle(1, q, &cards, 1)?[0], 0)
    }
    assert_eq!(book.pending(1), 0);
    drop(book);
    let mut book = Buch::open(&dir)?;
    book.reap()?;
    assert_eq!(book.pending(1), 0);
    assert_eq!(fs::metadata(dir.join("speicherbuch"))?.len(), 64);
    // Ein parallel gestarteter Unix-Prozess kann die Sperre bis exec erben.
    #[cfg(unix)]
    a.unlock()?;
    drop(a);
    book.reap()?;
    drop(book);
    let mut book = Buch::open(&dir)?;
    assert_eq!(fs::metadata(dir.join("speicherbuch"))?.len(), 0);
    book.reap()?;
    assert_eq!(book.pending(1), 0);
    drop(b);
    fs::remove_dir_all(dir)
}
#[test]
fn messwerte_lenken_auswahl() -> io::Result<()> {
    let dir = ordner("karten");
    let guard = acquire(&dir, 1)?;
    let mut book = Buch::open(&dir)?;
    let c = Card {
        bus: 1,
        free: 7000,
        total: 8192,
        display: true,
        load: 5,
        ..Default::default()
    };
    let cards = [
        c,
        Card {
            bus: 2,
            free: 24000,
            total: 24576,
            display: false,
            ..c
        },
    ];
    let mut job = [2, 0, 500, 11, 1000, 10, 0, 1];
    assert_eq!(book.handle(1, job, &cards, 0)?[1], 2);
    let release = [5, 0, 0, 0, 0, 0, 0, 0];
    book.handle(1, release, &cards, 1)?;
    for t in 1..=6 {
        job[1] = 1 + t % 2;
        job[6] = 1;
        assert_eq!(book.handle(1, job, &cards, t * 10)?[0], 0);
        let mut finish = release;
        finish[5] = job[1] * 1000;
        book.handle(1, finish, &cards, t * 10 + 1)?;
    }
    job[1] = 0;
    let r = book.handle(1, job, &cards, 70)?;
    assert_eq!((r[1], r[6]), (1, 1000));
    drop(guard);
    drop(book);
    fs::remove_dir_all(dir)
}
#[test]
fn ueberziehen_und_externer_prozess() -> io::Result<()> {
    let dir = ordner("extern");
    let a = acquire(&dir, 1)?;
    let b = acquire(&dir, 2)?;
    let cards = [Card {
        bus: 1,
        free: 16000,
        total: 20000,
        ..Default::default()
    }];
    let mut book = Buch::open(&dir)?;
    let mut f = [2, 1, 1000, 7, 16000, 100000, 0, 0];
    assert_eq!(book.handle(1, f, &cards, 0)?[0], 0);
    f[5] = 80000;
    assert_eq!(book.handle(2, f, &cards, 101000)?[0], 3);
    book.handle(1, [5, 0, 0, 0, 0, 0, 0, 0], &cards, 102000)?;
    assert_eq!(book.handle(2, f, &cards, 102001)?[0], 3);
    f[2] = 10000;
    f[3] = 8;
    f[7] = 1 << 63;
    assert_eq!(book.handle(1, f, &cards, 102010)?[0], 0);
    drop(a);
    drop(book);
    let mut book = Buch::open(&dir)?;
    book.reap()?;
    assert_eq!(book.pending(1), 10000);
    f[7] = 0;
    f[3] = 9;
    assert_eq!(book.handle(2, f, &cards, 103000)?[0], 2);
    drop(b);
    drop(book);
    fs::remove_dir_all(dir)
}
#[test]
fn journal_neustart_ohne_wiederbelebung() -> io::Result<()> {
    let dir = ordner("wal");
    let guard = acquire(&dir, 9)?;
    let mut book = Buch::open(&dir)?;
    let cards = [Card {
        bus: 1,
        free: 16000,
        total: 20000,
        ..Default::default()
    }];
    for m in 1..=64 {
        assert_eq!(
            book.handle(9, [2, 1, 1000, m, 1000, 100, 0, 0], &cards, 1)?[0],
            0
        );
        book.handle(9, [5, 0, 0, 0, 0, 0, 0, 0], &cards, 1)?;
    }
    assert_eq!(
        book.handle(9, [2, 1, 2500, 100, 3000, 100, 0, 0], &cards, 1)?[0],
        0
    );
    drop(book);
    let pfad = dir.join("speicherbuch");
    let mut datei = fs::File::options().append(true).open(&pfad)?;
    datei.write_all(&[0; 32])?;
    drop(datei);
    let mut book = Buch::open(&dir)?;
    assert_eq!(book.pending(1), 2500);
    assert_eq!(fs::metadata(&pfad)?.len(), 64);
    drop(book);
    drop(guard);
    fs::remove_dir_all(dir)
}
/// Kein einzelner Rahmen eines Clients darf den Dienst anhalten. Nur Schreibfehler
/// der Bücher sind ein Grund dafür. Clients ohne Sperrdatei werden abgelehnt.
#[test]
fn fehlerhafte_rahmen_halten_den_dienst_nicht_an() -> io::Result<()> {
    let dir = ordner("rahmen");
    // Nur die Clients 1 und 2 haben eine Sperrdatei, 3 und 4 nicht.
    let guards = [acquire(&dir, 1)?, acquire(&dir, 2)?];
    let mut book = Buch::open(&dir)?;
    let modell = Prozess(modellprozess());
    let cards = [
        Card {
            bus: 1,
            free: 7000,
            total: 8192,
            display: true,
            temp: Some(50),
            uuid: 3,
            ..Default::default()
        },
        Card {
            bus: 2,
            free: 24000,
            total: 24576,
            temp: None,
            ..Default::default()
        },
    ];
    let werte = [
        0,
        1,
        2,
        7,
        100,
        1000,
        20480,
        65535,
        65536,
        180_000,
        180_001,
        1 << 63,
        u64::MAX,
    ];
    let mut zufall = 0x2545_f491_4f6c_dd1du64;
    let mut wahl = |n: usize| {
        zufall ^= zufall << 13;
        zufall ^= zufall >> 7;
        zufall ^= zufall << 17;
        (zufall % n as u64) as usize
    };
    for t in 0..20_000u64 {
        // Clients 1 bis 4 sprechen Protokoll 3, 5 bis 8 Protokoll 4, wie in erlaubt().
        let id = 1 + wahl(8) as u64;
        let op = if id <= 4 {
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15][wahl(11)]
        } else {
            [0, 10, 11, 12, 13][wahl(5)]
        };
        let mut f = [op, 0, 0, 0, 0, 0, 0, 0];
        for w in &mut f[1..] {
            *w = werte[wahl(werte.len())];
        }
        if wahl(2) == 0 {
            f[1] = 1 + wahl(2) as u64;
        }
        if op == 2 && wahl(2) == 0 {
            // Häufiger gültige Zusagen, damit auch Belegen, Warmhalten und Fortsetzen laufen.
            f[2..8].copy_from_slice(&[
                100 + wahl(900) as u64,
                1 + wahl(3) as u64,
                u64::MAX,
                1 + wahl(500) as u64,
                0,
                0,
            ]);
        }
        if op == 11 {
            // Nur der eigene Modellprozess oder ungültige Kennungen, nie ein fremder Prozess.
            f[1] = [modell.0.id() as u64, 0, u64::MAX][wahl(3)];
        }
        book.handle(id, f, &cards, t * 50)
            .map_err(|e| io::Error::other(format!("Rahmen {f:?} von {id}: {e}")))?;
        if t % 97 == 0 {
            book.reap()?;
        }
    }
    drop(modell);
    book.reap()?;
    drop(book);
    drop(guards);
    fs::remove_dir_all(dir)
}
/// Fehlt die Sperrdatei einer verwaisten Zusage, startet der Dienst trotzdem.
#[test]
fn verwaiste_zusage_ohne_sperrdatei() -> io::Result<()> {
    let dir = ordner("ohne");
    let g = acquire(&dir, 1)?;
    let mut book = Buch::open(&dir)?;
    let cards = [Card {
        bus: 1,
        free: 7000,
        total: 8192,
        ..Default::default()
    }];
    assert_eq!(
        book.handle(1, [2, 1, 1000, 5, 2000, 100, 0, 0], &cards, 1)?[0],
        0
    );
    drop(book);
    drop(g);
    fs::remove_file(dir.join("client-1"))?;
    let mut book = Buch::open(&dir)?;
    book.reap()?;
    assert_eq!(book.pending(1), 0);
    drop(book);
    fs::remove_dir_all(dir)
}

#[test]
fn zeit_gleitend_und_nach_neustart() -> io::Result<()> {
    let dir = ordner("zeit");
    fs::write(dir.join("zeitbuch"), "1 1000 121000\n1 121000 181000\n")?;
    for _ in 0..2 {
        let mut b = Buch::open(&dir)?;
        assert!(!b.fits(1, 600999, 1));
        assert!(b.fits(2, 2000, 180_000));
        assert!(b.fits(1, 601000, 180_000));
        assert_eq!(b.rest(1, 900000, 180_001), 180_000);
    }
    fs::write(dir.join("zeitbuch"), "42 100 110\n+ 42 200100\n43 100")?;
    let mut b = Buch::open(&dir)?;
    assert!(!b.fits(42, 200101, 1));
    assert!(b.fits(43, 200102, 10));
    drop(b);
    assert_eq!(
        fs::read(dir.join("zeitbuch"))?,
        b"42 100 110\n+ 42 200100\n"
    );
    fs::write(dir.join("zeitbuch"), "42 100 x\n")?;
    assert!(Buch::open(&dir).is_err());
    fs::remove_dir_all(dir)
}
