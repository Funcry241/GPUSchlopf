//! Windows-Einzeltest. Kein Timer im GPUSchlopf-Dienst.
use gpuschlopf::{Client, Frame};
use std::os::windows::process::CommandExt;
use std::{env, fs, io, net::TcpListener, path::Path, process::Command, thread::sleep, time::{Duration, Instant}};

fn frei() -> io::Result<()> {
    TcpListener::bind("127.0.0.1:47410").map(|_| ()).map_err(|e|
        io::Error::other(format!("Port 47410 nicht frei. DepotSchlopf zuerst regulär beenden. {e}")))
}

fn verbinden(exe: &Path) -> io::Result<Client> {
    let dir = gpuschlopf::home()?;
    if let Ok(c) = Client::beobachten(&dir) {
        println!("Vorhandener GPUSchlopf-Dienst erreichbar.");
        return Ok(c);
    }
    println!("Starte GPUSchlopf. Dienstfenster offen lassen.");
    let mut kind = Command::new(exe).arg("--dienst").creation_flags(0x10).spawn()?;
    for _ in 0..150 {
        sleep(Duration::from_millis(200));
        if let Ok(c) = Client::beobachten(&dir) {
            return Ok(c);
        }
        if let Some(status) = kind.try_wait()? {
            return Err(io::Error::other(format!("GPUSchlopf-Start beendet ({status}). Laufenden Dienst und Treiber prüfen.")));
        }
    }
    Err(io::Error::other("GPUSchlopf nach 30 s nicht erreichbar."))
}

fn stand(c: &mut Client) -> io::Result<Frame> {
    c.modellzaehler()?.ok_or_else(|| io::Error::other(
        "Modellbilanz fehlt. Alten GPUSchlopf-Dienst regulär schließen und erneut starten."))
}

fn bestanden(d: &[u64], text: &str) -> bool {
    matches!(d, [1, 1, 1, 1, 0] | [1, 1, 2, 2, 0])
        && text.contains(" 1 Belege ausgewertet, 0 übersprungen. 0 offen.")
        && text.contains("GPUSchlopf · anfragen, besitzer, rechnen, fertig bestätigt · Ollama-Antwort · ")
}

fn lauf() -> io::Result<()> {
    frei()?;
    let exe = env::args_os().nth(1).ok_or(io::ErrorKind::InvalidInput)?;
    if exe == "check" { return Ok(()); }
    let bericht = Path::new("daten/lokale-ki/letzter-ausgang.txt");
    if bericht.try_exists()? || !Path::new("daten/journal.txt").is_file() {
        return Err(io::Error::other("Kein frischer Papierstand."));
    }
    let mut c = verbinden(Path::new(&exe))?;
    let vor = stand(&mut c)?;
    println!("Vorher (Platz, Anmeldung, Zusage, Abschluss, Ablehnung) {:?}", &vor[1..6]);
    frei()?;
    let mut depot = Command::new(env::var_os("ComSpec").ok_or(io::ErrorKind::NotFound)?)
        .args(["/d", "/c", r".\DepotSchlopf.cmd"]).creation_flags(0x10).spawn()?;
    println!("[5/5] Warte auf die erste lokale Analyse. Keine Bedienung oder Updates nötig.");
    let start = Instant::now();
    let mut meldung = 30;
    let text = loop {
        if let Ok(t) = fs::read_to_string(bericht) {
            if !t.trim().is_empty() {
                sleep(Duration::from_millis(500));
                if fs::read_to_string(bericht).ok().as_ref() == Some(&t) { break t; }
            }
        }
        if let Some(status) = depot.try_wait()? {
            break format!("Depot-Fenster beendet ({status}), kein Bericht.");
        }
        let sek = start.elapsed().as_secs();
        if sek >= 5400 { break "90 Minuten ohne Bericht. Depot-Fenster prüfen.".into(); }
        if sek >= meldung {
            println!("{sek} s · Noch kein Abschluss. Fortschritt in der Schaltwarte unter Lokale Analysen.");
            meldung += 30;
        }
        sleep(Duration::from_secs(2));
    };
    println!("{text}");
    let nach = stand(&mut c)?;
    println!("Nachher {:?}", &nach[1..6]);
    let mut d = [0; 5];
    for (i, n) in d.iter_mut().enumerate() {
        *n = nach[i+1].checked_sub(vor[i+1]).ok_or_else(|| io::Error::other("Zähler zurückgesetzt"))?;
    }
    let ergebnis = format!("Platz +{} · Anmeldung +{} · Zusage +{} · Abschluss +{} · Ablehnung +{}", d[0], d[1], d[2], d[3], d[4]);
    println!("{ergebnis}");
    if d[4] > 0 {
        if let Some(info) = c.modelldiagnose()? { println!("{info}"); }
    }
    let ok = bestanden(&d, &text);
    fs::write("../Ergebnis.txt", format!("Depot #798 a49edfb\n{ergebnis}\n{text}\nBestanden {ok}\n"))?;
    if !ok { return Err(io::Error::other("Einzeltest nicht eindeutig bestätigt. Siehe Bilanz und Bericht.")); }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match lauf() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => { eprintln!("{e}"); std::process::ExitCode::FAILURE }
    }
}

#[test]
fn beleg_und_bilanz() {
    let t = " 1 Belege ausgewertet, 0 übersprungen. 0 offen. GPUSchlopf · anfragen, besitzer, rechnen, fertig bestätigt · Ollama-Antwort · 123 ms gemessen.";
    assert!(bestanden(&[1,1,1,1,0], t));
    assert!(bestanden(&[1,1,2,2,0], t));
    for d in [[0;5], [1,1,1,0,0], [1,1,1,1,1], [2,2,2,2,0]] { assert!(!bestanden(&d,t)); }
    for feld in ["1 Belege", "0 offen", "fertig bestätigt", "Ollama-Antwort"] {
        assert!(!bestanden(&[1,1,1,1,0], &t.replace(feld, "")));
    }
}
