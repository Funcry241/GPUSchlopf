pub fn parse(line: &str) -> Result<String, String> {
    let fields: Vec<_> = line.rsplitn(9, ',').map(str::trim).collect();
    let [power, temp, load, free, used, total, driver, bus, name] = fields.as_slice() else {
        return Err("unvollständige Messzeile".into());
    };
    if name.is_empty() || bus.is_empty() || name.contains(',') {
        return Err("ungültige Gerätekennung oder Spaltenzahl".into());
    }
    let metric = |raw: &str, unit: &str| -> Result<String, String> {
        match raw.trim_matches(['[', ']']) {
            "N/A" | "Not Supported" | "Not Available" | "" => Ok("–".into()),
            _ if raw.parse::<f64>().is_ok_and(f64::is_finite) => Ok(format!("{raw} {unit}")),
            _ => Err(format!("unbekannter Messwert {raw}")),
        }
    };
    Ok(format!("{name}  (PCI {bus}, Treiber {driver})\n  VRAM gesamt {} | belegt {} | frei {}\n  GPU-Last {} | Temperatur {} | Leistung {}",
        metric(total,"MiB")?,metric(used,"MiB")?,metric(free,"MiB")?,
        metric(load,"%")?,metric(temp,"°C")?,metric(power,"W")?))
}
