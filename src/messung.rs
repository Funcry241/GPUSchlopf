// Neun geliehene Felder auf dem Stack. Nur das fertige Ergebnis braucht Heap-Speicher.
pub fn parse(line: &str) -> Result<String, String> {
    let mut fields = line.split(',').map(str::trim);
    let mut next = || fields.next().ok_or("unvollständige Messzeile");
    let name = next()?;
    let bus = next()?;
    let driver = next()?;
    let total = metric(next()?, " MiB")?;
    let used = metric(next()?, " MiB")?;
    let free = metric(next()?, " MiB")?;
    let load = metric(next()?, " %")?;
    let temp = metric(next()?, " °C")?;
    let power = metric(next()?, " W")?;
    if name.is_empty() || bus.is_empty() || fields.next().is_some() {
        return Err("ungültige Gerätekennung oder Spaltenzahl".into());
    }
    use std::fmt::Write;
    let mut result = String::with_capacity(line.len() + 140);
    write!(result,"{name}  (PCI {bus}, Treiber {driver})\n  VRAM gesamt {total} | belegt {used} | frei {free}\n  GPU-Last {load} | Temperatur {temp} | Leistung {power}").unwrap();
    Ok(result)
}

struct Metric<'a>(&'a str, &'static str);
impl std::fmt::Display for Metric<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)?;
        f.write_str(self.1)
    }
}
fn metric<'a>(raw: &'a str, unit: &'static str) -> Result<Metric<'a>, String> {
    match raw.trim_matches(['[', ']']) {
        "N/A" | "Not Supported" | "Not Available" | "" => Ok(Metric("–", "")),
        _ if raw.parse::<f64>().is_ok_and(f64::is_finite) => Ok(Metric(raw, unit)),
        _ => Err(format!("unbekannter Messwert {raw}")),
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn speicher_und_sensoren() {
        let s = super::parse("GPU A, 01:00.0, 555, 8192, 500, 7600, 12, 46, 37.25\r").unwrap();
        for field in [
            "GPU A",
            "01:00.0",
            "555",
            "gesamt 8192 MiB",
            "belegt 500 MiB",
            "frei 7600 MiB",
            "12 %",
            "46 °C",
            "37.25 W",
        ] {
            assert!(s.contains(field), "{field}");
        }
    }
    #[test]
    fn fehlend_ist_nicht_null() {
        let s =
            super::parse("GPU B, 02:00.0, 555, 24000, 0, N/A, 0, [Not Supported], [N/A]").unwrap();
        assert!(s.contains("frei –"));
        assert!(s.contains("0 %"));
        assert_eq!(s.matches('–').count(), 3);
    }
    #[test]
    fn fehlerhafte_daten() {
        for line in [
            "",
            "GPU, 01",
            "GPU, 01, 555, 1, 2, 3, 4, 5, NaN",
            "GPU, 01, 555, 1, 2, 3, 4, 5, 6, 7",
        ] {
            assert!(super::parse(line).is_err());
        }
    }
}
