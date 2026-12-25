use std::fmt::{Display, Formatter};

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
