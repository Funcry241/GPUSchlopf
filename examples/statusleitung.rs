//! Einmal öffnen, nur angeforderte Statuswerte lesen. Keine automatische Wiederholung.
use gpuschlopf::{home, tentakel::Statusleitung};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let client = args.next().ok_or("Client-ID fehlt")?.parse::<u64>()?;
    let mut reader = Statusleitung::verbinden(&home()?)?;
    for target in args {
        let job = match target.as_str() {
            "allgemein" => None,
            id => Some(id.parse::<u64>()?),
        };
        println!("{}", reader.status_v1(client, job)?.json());
    }
    Ok(())
}
