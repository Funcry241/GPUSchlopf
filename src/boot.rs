//! Ein Dienstneustart beweist keinen Systemneustart. Die Wanduhr kann springen.
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(windows)]
fn systemstart() -> Option<u128> {
    use windows::Wdk::System::SystemInformation::{
        NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS,
    };
    // SystemBootEnvironmentInformation, x64. Erstes Feld ist die BootIdentifier-GUID.
    // Nur das bekannte 32-Byte-Layout akzeptieren. Bei Fehler bleibt der Platz gesperrt.
    let mut daten = [0u64; 4];
    let mut len = 0u32;
    // SAFETY: Ausgerichteter, beschreibbarer Puffer mit exakt der angegebenen Länge.
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_INFORMATION_CLASS(90),
            daten.as_mut_ptr().cast(),
            32,
            &mut len,
        )
    };
    let wert = u128::from(daten[0]) | (u128::from(daten[1]) << 64);
    (status.0 == 0 && len == 32 && wert != 0).then_some(wert)
}
#[cfg(not(windows))]
fn systemstart() -> Option<u128> {
    None
}

fn pfad(dir: &Path, id: u64, pid: u32, start: u64) -> PathBuf {
    dir.join(format!("system-{id}-{pid}-{start}"))
}
pub fn merken(dir: &Path, id: u64, pid: u32, start: u64) {
    if let Some(boot) = systemstart() {
        // Ein abgebrochener Schreibvorgang darf nie als anderer Start gelten.
        let _ = fs::write(
            pfad(dir, id, pid, start),
            format!("{boot:032x}{:032x}", !boot),
        );
    }
}
pub fn entfernen(dir: &Path, id: u64, pid: u32, start: u64) {
    let _ = fs::remove_file(pfad(dir, id, pid, start));
}
pub fn gewechselt(dir: &Path, id: u64, pid: u32, start: u64) -> bool {
    let Some(jetzt) = systemstart() else {
        return false;
    };
    fs::read_to_string(pfad(dir, id, pid, start)).is_ok_and(|s| anderer_start(&s, jetzt))
}
fn anderer_start(text: &str, jetzt: u128) -> bool {
    if text.len() != 64 || !text.is_ascii() {
        return false;
    }
    let (a, b) = text.split_at(32);
    matches!((u128::from_str_radix(a,16),u128::from_str_radix(b,16)),(Ok(alt),Ok(kontrolle)) if alt!=0 && !alt==kontrolle && jetzt!=0 && jetzt!=alt)
}
#[test]
fn startnachweis() {
    let s = format!("{:032x}{:032x}", 5u128, !5u128);
    assert!(anderer_start(&s, 6));
    assert!(!anderer_start(&s, 5));
    assert!(!anderer_start(&s, 0));
    assert!(!anderer_start(&s[..63], 6));
    assert!(!anderer_start(&s.replacen('5', "4", 1), 6));
}
#[cfg(windows)]
#[test]
fn windows_startkennung_stabil() {
    let id = systemstart().unwrap();
    assert_eq!(systemstart(), Some(id));
}
