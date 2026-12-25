use std::fmt::{self, Display, Formatter};
pub struct Memory {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}
pub struct Card {
    pub name: String,
    pub bus: String,
    pub memory: Option<Memory>,
    pub load: Option<u32>,
    pub temp: Option<u32>,
    pub power: Option<u32>,
}
fn metric(f: &mut Formatter<'_>, value: Option<u32>, unit: &str) -> fmt::Result {
    match value {
        Some(x) => write!(f, "{x} {unit}"),
        None => f.write_str("–"),
    }
}
impl Display for Card {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}  (PCI {})", self.name, self.bus)?;
        const MIB: u64 = 1024 * 1024;
        if let Some(m) = &self.memory {
            writeln!(
                f,
                "  VRAM gesamt {} MiB | belegt {} MiB | frei {} MiB",
                m.total / MIB,
                m.used / MIB,
                m.free / MIB
            )?;
        } else {
            writeln!(f, "  VRAM –")?;
        }
        f.write_str("  GPU-Last ")?;
        metric(f, self.load, "%")?;
        f.write_str(" | Temperatur ")?;
        metric(f, self.temp, "°C")?;
        f.write_str(" | Leistung ")?;
        match self.power {
            Some(mw) => write!(f, "{}.{:03} W", mw / 1000, mw % 1000),
            None => f.write_str("–"),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn card() -> Card {
        Card {
            name: "GPU A".into(),
            bus: "01:00.0".into(),
            memory: Some(Memory {
                total: 8192 << 20,
                used: 500 << 20,
                free: 7600 << 20,
            }),
            load: Some(12),
            temp: Some(46),
            power: Some(37250),
        }
    }
    #[test]
    fn speicher_und_sensoren() {
        let s = card().to_string();
        for field in [
            "GPU A",
            "01:00.0",
            "gesamt 8192 MiB",
            "belegt 500 MiB",
            "frei 7600 MiB",
            "12 %",
            "46 °C",
            "37.250 W",
        ] {
            assert!(s.contains(field), "{field}");
        }
    }
    #[test]
    fn fehlend_ist_nicht_null() {
        let s = Card {
            memory: None,
            temp: None,
            load: Some(0),
            power: None,
            ..card()
        }
        .to_string();
        assert!(s.contains("0 %"));
        assert_eq!(s.matches('–').count(), 3);
    }
    #[test]
    fn milliwatt() {
        assert!(Card {
            power: Some(1),
            ..card()
        }
        .to_string()
        .contains("0.001 W"));
    }
}
