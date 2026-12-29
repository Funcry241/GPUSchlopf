//! Ausfallprobe an der echten Programmdatei: Dienstneustart und Clientabbruch. Keine Modellaufrufe.
use gpuschlopf::{home, now, Client};
use std::{
    io,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn start(exe: &Path, root: &Path) -> io::Result<(Server, Client)> {
    let dir = root.join(".gpuschlopf");
    let _ = std::fs::remove_file(dir.join("adresse"));
    let mut server = Server(
        Command::new(exe)
            .env("LOCALAPPDATA", root)
            .env("HOME", root)
            .arg("--dienst")
            .spawn()?,
    );
    for _ in 0..500 {
        if server.0.try_wait()?.is_some() {
            break;
        }
        if dir.join("adresse").exists() {
            if let Ok(c) = Client::connect(&dir) {
                return Ok((server, c));
            }
        }
        thread::sleep(Duration::from_millis(10))
    }
    Err(io::Error::other("Dienststart fehlgeschlagen"))
}
fn probe(exe: &Path, root: &Path) -> io::Result<()> {
    let (server, mut c) = start(exe, root)?;
    let dir = root.join(".gpuschlopf");
    c.refresh()?;
    for i in 1..=50 {
        assert_eq!(c.reserve(0, 1, i, 1)?[0], 0);
        assert_eq!(c.release()?[0], 0);
    }
    let s = c.snapshot().unwrap();
    let row = s[2..]
        .as_chunks::<6>()
        .0
        .iter()
        .find(|r| r[2] > 2048 && r[0] != 0)
        .ok_or_else(|| io::Error::other("Keine geeignete Karte"))?;
    let bus = row[0];
    let size = row[2] * 2 / 3;
    let mut child = Command::new(std::env::current_exe()?)
        .env("LOCALAPPDATA", root)
        .env("HOME", root)
        .args(["abbruch", &bus.to_string(), &size.to_string()])
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("bereit").exists() {
        if Instant::now() > deadline || child.try_wait()?.is_some() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("Probeclient"));
        }
        thread::sleep(Duration::from_millis(10))
    }
    drop(c);
    drop(server);
    let result = start(exe, root);
    let (server, mut b) = match result {
        Ok(ok) => ok,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
    };
    let refused = b.reserve(bus, size, 2000, size);
    child.kill()?;
    child.wait()?;
    assert_eq!(refused?[0], 2);
    b.refresh()?;
    let answer = b.reserve(bus, size, 2000, size)?;
    if answer[0] != 0 {
        return Err(io::Error::other("Freigabe nach Abbruch noch unbestätigt. Bei schwankendem Fremdverbrauch erneut prüfen."));
    }
    b.release()?;
    drop(b);
    drop(server);
    println!("Dienstneustart, konkurrierende Zusage und Clientabbruch geprüft");
    Ok(())
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [op, bus, mib] = &args[..] {
        assert_eq!(op, "abbruch");
        let dir = home()?;
        let mut c = Client::connect(&dir)?;
        let size = mib.parse().unwrap();
        assert_eq!(c.reserve(bus.parse().unwrap(), size, 1001, size)?[0], 0);
        std::fs::write(dir.join("bereit"), b"1")?;
        thread::sleep(Duration::from_secs(30));
        return Ok(());
    }
    let [exe] = &args[..] else {
        return Err(io::Error::other("Pfad zu gpuschlopf angeben"));
    };
    let dir = std::env::temp_dir().join(format!("gpu-probe-{}-{}", std::process::id(), now()));
    std::fs::create_dir(&dir)?;
    let result = probe(Path::new(exe), &dir);
    let _ = std::fs::remove_dir_all(dir);
    result
}
