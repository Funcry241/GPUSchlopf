use super::*;
const BEGIN: Frame = [21, 7, 9, 91, 6000, 0, 0, 0];
const STEP: Frame = [23, 7, 9, 1, 1000, 100, 0, 0];
const START: Frame = [24, 7, 9, 1, 0, 0, 0, 0];
const END: Frame = [26, 7, 9, 2, 111, 0, 0, 0];
struct Duplex(io::PipeReader, io::PipeWriter);
impl Read for Duplex {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}
impl Write for Duplex {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.1.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.1.flush()
    }
}
fn pipes() -> (Duplex, Duplex) {
    let (a, b) = io::pipe().unwrap();
    let (c, d) = io::pipe().unwrap();
    (Duplex(a, d), Duplex(c, b))
}
#[test]
fn malformed_status() {
    for f in [
        [0; 8],
        [0, 2, 5, 5000, 0, 2, 2, 0],
        [0, 1, 1, 5000, 6, 2, 2, 0],
        [0, 1, 1, 6000, 0, 2, 2, 0],
    ] {
        assert!(Status::decode(7, None, f).is_err());
    }
}
#[test]
fn timeout_quarantine() {
    let (a, mut b) = pipes();
    let t = thread::spawn(move || {
        assert_eq!(read(&mut b).unwrap(), HELLO);
        write(&mut b, [0, 5, 77, 111, 1, 1, 0, 0]).unwrap();
        read(&mut b).unwrap();
        thread::sleep(Duration::from_millis(70));
        let _ = write(&mut b, [0; 8]);
    });
    let mut l = Leitung::open(HELLO, || Ok(a)).unwrap();
    assert!(l.status(7, None, Duration::from_millis(10)).is_err());
    assert!(l.aufruf(BEGIN).is_err());
    t.join().unwrap();
}
#[test]
fn reject_downgrade_and_wrong_mode() {
    for reply in [[0, 5, 77, 111, 1, 0, 0, 0], [0, 5, 77, 111, 1, 1, 0, 0]] {
        let (a, mut b) = pipes();
        thread::spawn(move || {
            assert_eq!(read(&mut b).unwrap(), READ_ONLY);
            write(&mut b, reply).unwrap();
        });
        assert!(Leitung::open(READ_ONLY, || Ok(a)).is_err());
    }
}
#[test]
fn malformed_status_closes_reader() {
    let (a, mut b) = pipes();
    let t = thread::spawn(move || {
        read(&mut b).unwrap();
        write(&mut b, [0, 5, 77, 111, 1, 1, 0, 1]).unwrap();
        read(&mut b).unwrap();
        write(&mut b, [0; 8]).unwrap();
        assert!(read(&mut b).is_err());
    });
    let mut l = Statusleitung(Leitung::open(READ_ONLY, || Ok(a)).unwrap());
    assert!(l.status_v1(7, None).is_err());
    assert!(l.status_v1(7, None).is_err());
    drop(l);
    t.join().unwrap();
}

#[test]
fn invalid_grants_quarantine_wire() {
    for (req, reply) in [
        (BEGIN, [0; 8]),
        (BEGIN, [0, 1, 6000, 3, 0, 42, 7000, 0]),
        (BEGIN, [0, 1, 6000, 0, 0, 0, 7000, 0]),
        (STEP, [0, 99, 1, 0, 0, 0, 0, 0]),
        (STEP, [0, 1001, 1, 0, 0, 0, 0, 0]),
        (START, [0, 1, 0, 0, 0, 0, 0, 0]),
        (END, [6; 8]),
    ] {
        let (a, mut b) = pipes();
        let t = thread::spawn(move || {
            assert_eq!(read(&mut b).unwrap(), HELLO);
            write(&mut b, [0, 5, 77, 111, 1, 1, 0, 0]).unwrap();
            assert_eq!(read(&mut b).unwrap(), req);
            write(&mut b, reply).unwrap();
            assert!(read(&mut b).is_err());
        });
        let mut l = Leitung::open(HELLO, || Ok(a)).unwrap();
        assert!(l.aufruf(req).is_err());
        assert!(l.tx.is_none());
        t.join().unwrap();
    }
}
#[test]
fn inconsistent_status_never_ready() {
    for r in [
        [0, 1, 1, 5000, 4, 0, 1, 1],
        [0, 1, 1, 5000, 5, 0, 0, 0],
        [0, 1, 1, 5000, 1, 1, 0, 1],
        [0, 4, 6, 5000, 6, 1, 2, 0],
        [0, 3, 7, 5000, 2, 0, 0, 0],
    ] {
        assert!(Status::decode(7, Some(9), r).is_err());
    }
}
