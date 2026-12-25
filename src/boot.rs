//! Die Sitzung des Modellservers überlebt einen Dienstneustart.
//! Die Windows-Startkonfiguration und die aktuelle Wanduhr sind kein Nachweis.
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq)]
enum Stand {
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "Nur Windows liefert WTS-Anmeldungen")
    )]
    Anmeldung(i64),
    #[cfg(any(windows, test))]
    Beendet,
    Unklar,
}

#[cfg(windows)]
fn sitzung(pid: u32) -> Option<u32> {
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    let mut id = 0;
    // SAFETY: Beschreibbares DWORD. Sitzung 0 hat keinen Benutzernachweis.
    unsafe { ProcessIdToSessionId(pid, &mut id) }.ok()?;
    (id != 0 && id != u32::MAX).then_some(id)
}
#[cfg(not(windows))]
fn sitzung(_: u32) -> Option<u32> {
    None
}

#[cfg(windows)]
fn abfragen(id: u32) -> Stand {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::ERROR_CTX_WINSTATION_NOT_FOUND,
            System::RemoteDesktop::{
                WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW,
            },
        },
    };
    let mut p = PWSTR::null();
    let mut len = 0;
    // SAFETY: Lokaler Server, zwei gültige Ausgaben. Der von WTS angelegte
    // Speicher wird vor der Rückgabe genau einmal freigegeben.
    unsafe {
        if let Err(e) = WTSQuerySessionInformationW(None, id, WTSSessionInfo, &mut p, &mut len) {
            return if e.code() == ERROR_CTX_WINSTATION_NOT_FOUND.to_hresult() {
                Stand::Beendet
            } else {
                Stand::Unklar
            };
        }
        if p.is_null() {
            return Stand::Unklar;
        }
        let mut stand = Stand::Unklar;
        if len as usize >= std::mem::size_of::<WTSINFOW>() {
            let info = p.0.cast::<WTSINFOW>().read_unaligned();
            // Auch eine getrennte Sitzung kann noch laufende Prozesse haben.
            if info.SessionId == id && info.LogonTime > 0 && info.UserName[0] != 0 {
                stand = Stand::Anmeldung(info.LogonTime);
            }
        }
        WTSFreeMemory(p.0.cast());
        stand
    }
}
#[cfg(not(windows))]
fn abfragen(_: u32) -> Stand {
    Stand::Unklar
}

fn pfad(dir: &Path, id: u64, pid: u32, start: u64) -> PathBuf {
    dir.join(format!("sitzung-{id}-{pid}-{start}"))
}
pub fn merken(dir: &Path, id: u64, pid: u32, start: u64) {
    let Some(sid) = sitzung(pid) else { return };
    if let Stand::Anmeldung(zeit) = abfragen(sid) {
        // Der Prozess muss nach der Abfrage noch genau derselbe sein.
        if crate::prozess::start(pid).ok().flatten() == Some(start) {
            let text = format!("{sid} {zeit} {} {}", !sid, !zeit);
            let _ = fs::write(pfad(dir, id, pid, start), text);
        }
    }
}
pub fn entfernen(dir: &Path, id: u64, pid: u32, start: u64) {
    let _ = fs::remove_file(pfad(dir, id, pid, start));
}
pub fn gewechselt(dir: &Path, id: u64, pid: u32, start: u64) -> bool {
    fs::read_to_string(pfad(dir, id, pid, start)).is_ok_and(|s| nachweis(&s, abfragen))
}
fn nachweis(text: &str, lesen: impl FnOnce(u32) -> Stand) -> bool {
    let mut teile = text.split(' ');
    let (Some(sid), Some(alt)) = (
        teile.next().and_then(|s| s.parse::<u32>().ok()),
        teile.next().and_then(|s| s.parse::<i64>().ok()),
    ) else {
        return false;
    };
    if sid == 0 || sid == u32::MAX || alt <= 0 || text != format!("{sid} {alt} {} {}", !sid, !alt) {
        return false;
    }
    match lesen(sid) {
        Stand::Anmeldung(zeit) => zeit > 0 && zeit != alt,
        #[cfg(any(windows, test))]
        Stand::Beendet => true,
        Stand::Unklar => false,
    }
}
#[test]
fn sitzungsnachweis() {
    let s = format!("4 700 {} {}", !4u32, !700i64);
    assert!(nachweis(&s, |id| {
        assert_eq!(id, 4);
        Stand::Anmeldung(800)
    }));
    assert!(nachweis(&s, |_| Stand::Beendet));
    for status in [Stand::Unklar, Stand::Anmeldung(700), Stand::Anmeldung(0)] {
        assert!(!nachweis(&s, |_| status));
    }
    for text in [
        &s[..s.len() - 1],
        &s.replace("700", "701"),
        &format!("0 700 {} {}", !0u32, !700i64),
        "",
    ] {
        assert!(!nachweis(text, |_| panic!("ungültiger Nachweis")));
    }
}
#[cfg(windows)]
#[test]
fn laufende_sitzung_bleibt_gesperrt() {
    let pid = std::process::id();
    if let Some(sid) = sitzung(pid) {
        let s = abfragen(sid);
        assert_ne!(s, Stand::Beendet);
        if let Stand::Anmeldung(t) = s {
            assert_eq!(abfragen(sid), Stand::Anmeldung(t));
        }
    }
}

#[cfg(windows)]
#[test]
fn nicht_vorhandene_sitzung_ist_beendet() {
    assert_eq!(abfragen(0x7fff_fff0), Stand::Beendet);
}
