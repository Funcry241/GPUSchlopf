use std::fmt::Write;

#[cfg(target_arch = "x86_64")]
fn cpu(out: &mut String) {
    use std::arch::x86_64::__cpuid;
    let v = __cpuid(0);
    let vendor = [v.ebx, v.edx, v.ecx].map(u32::to_le_bytes).concat();
    let mut name = Vec::new();
    if __cpuid(0x80000000).eax >= 0x80000004 {
        for leaf in 0x80000002..=0x80000004 {
            let x = __cpuid(leaf);
            for w in [x.eax, x.ebx, x.ecx, x.edx] {
                name.extend(w.to_le_bytes());
            }
        }
    }
    writeln!(
        out,
        "CPU: {} · {}",
        String::from_utf8_lossy(&vendor),
        String::from_utf8_lossy(&name).trim_matches('\0').trim()
    )
    .unwrap();
    out.push_str("Nutzbare CPU-Erweiterungen:");
    macro_rules! features {($($f:tt),*)=>{$(if is_x86_feature_detected!($f){out.push_str(concat!(" ",$f));})*}}
    features!(
        "sse2", "sse3", "ssse3", "sse4.1", "sse4.2", "avx", "avx2", "fma", "avx512f", "avx512bw",
        "avx512vl"
    );
    out.push('\n');
}

#[cfg(any(windows, test))]
pub fn topology(mut data: &[u8]) -> Option<String> {
    // SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, Windows x64. Keine Zeiger
    // auf den variabel langen Union-Inhalt bilden. Jede Länge einzeln prüfen.
    fn word(b: &[u8], pos: usize) -> Option<u32> {
        Some(u32::from_le_bytes(b.get(pos..pos + 4)?.try_into().ok()?))
    }
    let mut cores = 0;
    let mut threads = 0;
    let mut caches = [0u64; 3];
    let mut nodes = std::collections::BTreeMap::new();
    while !data.is_empty() {
        let size = word(data, 4)? as usize;
        if size < 8 || size > data.len() {
            return None;
        }
        let (r, rest) = data.split_at(size);
        data = rest;
        let kind = word(r, 0)?;
        match kind {
            0 | 1 | 6 => {
                let groups = u16::from_le_bytes(r.get(30..32)?.try_into().ok()?).max(1);
                let mut count = 0;
                for g in 0..groups as usize {
                    let p = 32 + 16 * g;
                    count += u64::from_le_bytes(r.get(p..p + 8)?.try_into().ok()?).count_ones();
                }
                if kind == 0 {
                    cores += 1;
                    threads += count;
                } else {
                    nodes.insert(word(r, 8)?, count);
                }
            }
            2 => {
                let level = *r.get(8)?;
                if (1..=3).contains(&level) {
                    caches[level as usize - 1] += word(r, 12)? as u64;
                }
            }
            _ => {}
        }
    }
    if cores == 0 {
        return None;
    }
    let mut s =
        format!("Kerne: {cores} physisch · {threads} logisch\nCache gesamt (Daten und Code):");
    for (i, n) in caches.into_iter().enumerate() {
        write!(s, " L{} ", i + 1).unwrap();
        if n == 0 {
            s.push('–')
        } else {
            write!(s, "{} KiB", n / 1024).unwrap();
        }
    }
    s.push_str("\nNUMA (Knoten → logische CPUs):");
    if nodes.is_empty() {
        s.push_str(" –");
    }
    for (n, c) in nodes {
        write!(s, " {n} → {c}").unwrap();
    }
    Some(s)
}

pub fn describe() -> String {
    let mut s = String::new();
    #[cfg(target_arch = "x86_64")]
    cpu(&mut s);
    #[cfg(windows)]
    crate::win::system(&mut s);
    #[cfg(target_os = "linux")]
    {
        use std::fs::read_to_string as read;
        if let Ok(info) = read("/proc/cpuinfo") {
            let mut cores = std::collections::BTreeSet::new();
            let mut threads = 0;
            for block in info.split("\n\n") {
                let mut package = None;
                let mut core = None;
                for line in block.lines() {
                    if let Some((field, val)) = line.split_once(':') {
                        match field.trim() {
                            "processor" => threads += 1,
                            "physical id" => package = Some(val.trim()),
                            "core id" => core = Some(val.trim()),
                            _ => {}
                        }
                    }
                }
                if let (Some(p), Some(c)) = (package, core) {
                    cores.insert((p, c));
                }
            }
            if cores.is_empty() {
                writeln!(s, "Logische CPUs: {threads}").unwrap();
            } else {
                writeln!(s, "Kerne: {} physisch · {threads} logisch", cores.len()).unwrap();
            }
        }
        if let Ok(info) = read("/proc/meminfo") {
            for line in info
                .lines()
                .filter(|l| l.starts_with("MemTotal:") || l.starts_with("MemAvailable:"))
            {
                writeln!(s, "{line}").unwrap();
            }
        }
        if let Ok(nodes) = read("/sys/devices/system/node/online") {
            writeln!(s, "NUMA: {}", nodes.trim()).unwrap();
        } else {
            s.push_str("NUMA: –\n");
        }
        for i in 0..8 {
            let dir = format!("/sys/devices/system/cpu/cpu0/cache/index{i}");
            let Ok(size) = read(format!("{dir}/size")) else {
                if i == 0 {
                    s.push_str("Cache: –\n");
                }
                break;
            };
            let level = read(format!("{dir}/level")).unwrap_or_default();
            let kind = read(format!("{dir}/type")).unwrap_or_default();
            writeln!(s, "CPU0 L{} {}: {}", level.trim(), kind.trim(), size.trim()).unwrap();
        }
    }
    s
}
#[cfg(test)]
mod tests {
    #[test]
    fn topology() {
        let mut data = [0u8; 144];
        for i in 0..3 {
            data[i * 48] = i as u8;
            data[i * 48 + 4] = 48;
            data[i * 48 + 32] = 3;
        }
        data[104] = 2;
        data[110] = 4;
        let s = super::topology(&data).unwrap();
        for t in ["1 physisch", "2 logisch", "L2 256 KiB", "0 → 2"] {
            assert!(s.contains(t), "{s}");
        }
        assert!(super::topology(&data[..143]).is_none());
        data[4] = 0;
        assert!(super::topology(&data).is_none());
    }
}
