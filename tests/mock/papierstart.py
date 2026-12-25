"""Echter Windows-Starter mit lokalem Git-Remote, ohne Depot oder GPU."""
import os
from pathlib import Path
import socket
import subprocess
import tempfile

source = Path("Papierlauf.cmd").read_text(encoding="ascii")
pin = "d60748b08bf9e4bf326e301d2ee923d28e023326"
old = "6d95767580c2bc2550879551531a9b899e4f3e57"
with tempfile.TemporaryDirectory(prefix="Papier Test ") as tmp:
    root = Path(tmp)
    repo = root / "origin"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q")
    (repo / ".gitignore").write_text("/daten/\n")
    (repo / "DepotSchlopf.cmd").write_text("@echo gestartet>>daten\\start.txt\n")
    (repo / "Cargo.lock").write_text("version = 4\n")
    git("add", ".")
    commit = ("-c", "user.name=Test", "-c", "user.email=test@example.org",
              "commit", "-qm", "Test")
    git(*commit)
    previous = git("rev-parse", "HEAD")
    (repo / "neu.txt").write_text("798")
    git("add", ".")
    git(*commit)
    current = git("rev-parse", "HEAD")
    git("update-ref", "refs/pull/798/head", "HEAD")
    fake = root / "target/release"
    fake.mkdir(parents=True)
    (fake / "gpuschlopf.exe").touch()
    tools = root / "tools"
    tools.mkdir()
    (tools / "papierbeleg.toml").write_text(
        '[package]\nname="probe"\nversion="0.1.0"\nedition="2021"\n'
        '[[bin]]\nname="probe"\npath="papierbeleg.rs"\n')
    (tools / "papierbeleg.rs").write_text(
        'fn main(){std::fs::create_dir("daten").unwrap();'
        'std::fs::write("daten/journal.txt","Test").unwrap();}')
    script = source.replace("https://github.com/Funcry241/DepotSchlopf.git",
                            '"' + str(repo) + '"')
    script = script.replace('"%GPU%" --bilanz', '(echo bilanz)>>"%BASIS%\\bilanz.txt"')
    script = script.replace('start "DepotSchlopf Papierpruefung"', 'start "" /wait')
    script = script.replace("choice /c JN /m", "echo").replace("pause", "rem pause")
    script = script.replace('if not "%errorlevel%"=="1" exit /b 1', "rem bestaetigt")
    script = script.replace(old, previous)
    assert pin in script and "refs/pull/798/head" in script

    def run(name, ok, expected=current):
        data = root / name
        data.mkdir(exist_ok=True)
        (root / "test.cmd").write_text(script.replace(pin, expected), encoding="ascii")
        result = subprocess.run(["cmd", "/d", "/c", "test.cmd"], cwd=root,
                                env=dict(os.environ, LOCALAPPDATA=str(data)), timeout=90)
        assert result.returncode == (0 if ok else 1), name
        return data / "GPUSchlopf-Test" / "Depot-798"

    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 47410))
        sock.listen()
        assert not run("belegt", False).exists()
    wrong = run("falsch", False, pin)
    assert not (wrong / "DepotSchlopf.cmd").exists()
    assert not (wrong.parent / "bilanz.txt").exists()
    folder = run("test", True)
    journal = folder / "daten/journal.txt"
    assert journal.read_text() == "Test"
    journal.write_bytes(b"bestehendes Journal")
    part = folder / "daten/archiv.part"
    part.write_bytes(b"Teil")
    subprocess.run(["git", "checkout", "--detach", previous], cwd=folder, check=True)
    run("test", True)
    assert (folder / "neu.txt").exists()
    run("test", True)
    (folder / "neu.txt").write_text("lokal")
    run("test", False)
    assert (folder / "neu.txt").read_text() == "lokal"
    assert journal.read_bytes() == b"bestehendes Journal"
    assert part.read_bytes() == b"Teil"
    assert (folder / "daten/start.txt").read_text().splitlines() == ["gestartet"] * 3
    assert (folder.parent / "bilanz.txt").read_text().splitlines() == ["bilanz"] * 6
    foreign = root / "fremd/GPUSchlopf-Test/Depot-798"
    foreign.mkdir(parents=True)
    run("fremd", False)
    assert not list(foreign.iterdir())
