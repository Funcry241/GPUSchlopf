//! Adapter für DepotSchlopfs lokale Papierauswertung. Keine Handelsbefehle.
use gpuschlopf::{home, now, Client, Job};
use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

fn model_id(name: &str) -> io::Result<u64> {
    if name.is_empty()
        || name.len() > 120
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-:/".contains(&c))
        || name
            .split(['-', ':', '/'])
            .any(|s| s.eq_ignore_ascii_case("cloud"))
    {
        return Err(io::Error::other("Lokaler Modellname erforderlich"));
    }
    // Stabile Modellnummer für kooperierende Projekte.
    Ok(name.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(b.to_ascii_lowercase())).wrapping_mul(0x100000001b3)
    }))
}
fn command(path: &Path, model: &str, analyse: bool) -> Command {
    let mut c = Command::new(path);
    c.env("DEPOTSCHLOPF_OLLAMA_PORT", "11435").args([
        "lokale-ki",
        if analyse { "sparsam" } else { "status" },
        model,
    ]);
    c
}
fn unloaded(path: &Path, model: &str) -> io::Result<()> {
    let status = command(path, model, false).output()?;
    if !status.status.success()
        || String::from_utf8_lossy(&status.stdout).trim() != r#"{"entladen":true}"#
    {
        return Err(io::Error::other("Entladung unbestätigt"));
    }
    Ok(())
}
fn run(path: &Path, model: &str, input: &[u8]) -> io::Result<()> {
    let mut child = command(path, model, true).stdin(Stdio::piped()).spawn()?;
    let result = child.stdin.take().unwrap().write_all(input);
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(io::Error::other("Papierauswertung fehlgeschlagen"));
    }
    Ok(())
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [exe, model, pci, memory, headroom] = &args[..] else {
        return Err(io::Error::other(
            "depot_berater.exe Modell fest-gebundene-PCI MiB Prozessspielraum-MiB",
        ));
    };
    let path = Path::new(exe).canonicalize()?;
    if !Path::new("kodex/festschreibung.txt").is_file() {
        return Err(io::Error::other("Aus dem DepotSchlopf-Stammordner starten"));
    }
    let bus = u64::from_str_radix(&pci.replace([':', '.'], ""), 16).map_err(io::Error::other)?;
    if bus == 0 {
        return Err(io::Error::other("Feste Ollama-Karte erforderlich"));
    }
    let job = Job {
        bus,
        model: model_id(model)?,
        mib: memory.parse().map_err(io::Error::other)?,
        headroom: headroom.parse().map_err(io::Error::other)?,
        duration_ms: 100_000,
        interactive: true,
    };
    let mut input = Vec::new();
    io::stdin().take(20001).read_to_end(&mut input)?;
    if input.is_empty() || input.len() > 20000 || std::str::from_utf8(&input).is_err() {
        return Err(io::Error::other("1 bis 20000 Byte UTF-8 erwartet"));
    }
    let start = Instant::now();
    let mut client = Client::connect(&home()?)?;
    unloaded(&path, model)?;
    let r = client.external(job)?;
    if r[0] != 0 || r[1] != bus || r[4].saturating_sub(now()) < 90000 {
        return Err(io::Error::other(format!(
            "Keine ausreichende Zusage (Status {})",
            r[0]
        )));
    }
    let work = Instant::now();
    run(&path, model, &input)?;
    let elapsed = work.elapsed();
    unloaded(&path, model)?;
    if client.finish(elapsed)?[0] != 0 {
        return Err(io::Error::other("Freigabe fehlgeschlagen"));
    }
    eprintln!(
        "Papierauswertung {:.3?} · gesamt {:.3?}",
        elapsed,
        start.elapsed()
    );
    if now() > r[4] {
        return Err(io::Error::other("Zeitfenster überschritten"));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_papier() {
        assert!(model_id("x:cloud").is_err());
        assert!(model_id("ab cd").is_err());
        assert_eq!(model_id("Test:1").unwrap(), model_id("test:1").unwrap());
        for (analyse, mode) in [(true, "sparsam"), (false, "status")] {
            let c = command(Path::new("depot_berater"), "test:1", analyse);
            assert_eq!(
                c.get_args().collect::<Vec<_>>(),
                ["lokale-ki", mode, "test:1"]
            )
        }
    }
    #[cfg(unix)]
    #[test]
    fn lokaler_prozess() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let file =
            std::env::temp_dir().join(format!("test-berater-{}-{}", std::process::id(), now()));
        std::fs::write(
            &file,
            r#"#!/bin/sh
test "$1" = lokale-ki && test "$3" = test && test "$DEPOTSCHLOPF_OLLAMA_PORT" = 11435 || exit 1
case "$2" in
status) echo '{"entladen":true}' ;;
sparsam) test "$(cat)" = Papier ;;
*) exit 1 ;;
esac
"#,
        )?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700))?;
        unloaded(&file, "test")?;
        run(&file, "test", b"Papier")?;
        std::fs::remove_file(file)
    }
}
