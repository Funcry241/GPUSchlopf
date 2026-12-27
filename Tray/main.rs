#![windows_subsystem = "windows"]
#![allow(dead_code)]
mod hardware;
mod messwerte;
mod nv;
mod update;
mod win;
extern "C" {
    fn tray_main(trial: i32, version: *const u16) -> i32;
}
fn main() {
    let mode = std::env::args_os().nth(1);
    let command = mode.as_ref().and_then(|v| v.to_str());
    if command == Some("--tray-version") {
        println!("{}", update::VERSION.trim());
        return;
    }
    if command != Some("--host") {
        let version: Vec<u16> = format!("GPUSchlopf  ·  r21  ·  Tray {}\0", update::VERSION.trim())
            .encode_utf16()
            .collect();
        std::process::exit(unsafe {
            tray_main((command == Some("--nach-update")) as i32, version.as_ptr())
        });
    }
    let run = || -> Result<(), String> {
        let dir = gpuschlopf::home().map_err(|e| e.to_string())?;
        let mut s = nv::Session::open()?;
        gpuschlopf::serve(dir,move || s.sensors()).map_err(|e|{
        if matches!(gpuschlopf::abbruch(&e),Some(gpuschlopf::Abbruch::LaeuftBereits)){
            "Ein Dienst läuft bereits. Erst laufende Aufträge und Modellprozesse abschließen, dann das bisherige Dienstfenster schließen und erneut starten.".into()
        } else {e.to_string()}
    })
    };
    if let Err(e) = run() {
        println!("E{}", e.replace(['\n', '\r'], " "));
        std::process::exit(1);
    }
}
