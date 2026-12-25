use std::fmt::{Display, Formatter};
use std::io::Read;

pub struct Zeit(pub u64);
impl Display for Zeit {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let us = self.0;
        if us >= 100_000 {
            let ms = us.saturating_add(500) / 1000;
            write!(f, "{},{:03} s", ms / 1000, ms % 1000)
        } else if us >= 1000 {
            write!(f, "{},{:03} ms", us / 1000, us % 1000)
        } else {
            write!(f, "{us} µs")
        }
    }
}

fn read_reference(data: &str, key: &str) -> Option<u64> {
    let (us, saved) = data.split_once('\n')?;
    if saved != key || key.is_empty() {
        return None;
    }
    us.parse().ok().filter(|x| *x > 0)
}
pub fn reference(key: &str) -> Option<u64> {
    let path = std::env::current_exe().ok()?.with_file_name("r2.referenz");
    let mut buf = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(4097)
        .read_to_string(&mut buf)
        .ok()?;
    if buf.len() > 4096 {
        return None;
    }
    read_reference(&buf, key)
}
pub fn delta(old: u64, now: u64) -> String {
    use std::cmp::Ordering::*;
    match old.cmp(&now) {
        Greater => format!("etwa {} gespart", Zeit(old - now)),
        Less => format!("etwa {} länger", Zeit(now - old)),
        Equal => "gleich lang".into(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vergleich() {
        assert_eq!(delta(400000, 100000), "etwa 0,300 s gespart");
        assert_eq!(delta(1, 11), "etwa 10 µs länger");
        assert_eq!(delta(1, 1), "gleich lang");
        assert_eq!(Zeit(1350).to_string(), "1,350 ms");
    }
    #[test]
    fn nur_passende_referenz() {
        assert_eq!(read_reference("350000\nA", "A"), Some(350000));
        for s in ["0\nA", "42\nB", "x\nA", "42"] {
            assert_eq!(read_reference(s, "A"), None);
        }
    }
}
