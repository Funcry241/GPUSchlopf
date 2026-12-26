#![windows_subsystem = "windows"]
#![allow(dead_code)]
mod hardware;
mod messwerte;
mod nv;
mod win;
extern "C" {
    fn tray_main() -> i32;
}
fn main() {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--host")) {
        std::process::exit(unsafe { tray_main() });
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
