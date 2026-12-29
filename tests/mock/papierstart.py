"""Windows: echter Git-Abruf, Cargo, Rust-Bilanztest und lokaler Depot-Ersatz."""
from pathlib import Path
import os
import subprocess
import tempfile

source = Path("Papierlauf.cmd").read_text(encoding="ascii")
pin = "a49edfb4ad0b77799f66a3cae987680b39c94a36"
root = Path.cwd()
assert pin in source
subprocess.run(["cargo", "test", "--locked", "--example", "papier798"], check=True)
with tempfile.TemporaryDirectory(prefix="Papier Test ") as tmp:
    data = Path(tmp)
    repo = data / "origin"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q")
    (repo / "DepotSchlopf.cmd").write_text("@echo gestartet>start.txt\n")
    (repo / "Cargo.toml").write_text('[workspace]\nmembers=["crates/*"]\nresolver="2"\n')
    (repo / "crates").mkdir()
    for name in ("depot_kern", "depot_journal"):
        (repo / "crates" / name / "src").mkdir(parents=True)
        (repo / "crates" / name / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n')
        (repo / "crates" / name / "src/lib.rs").write_text('pub fn test() {}')
    (repo / "ersatz.rs").write_text(
        'fn main(){depot_kern::test();depot_journal::test();'
        'std::fs::write("daten/journal.txt","Probe").unwrap();}')
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=repo, check=True)
    git("add", ".")
    git("-c", "user.name=Test", "-c", "user.email=test@example.org",
        "commit", "-qm", "Test")
    git("update-ref", "refs/pull/798/head", "HEAD")
    import socket
    for case in ["abweichung", "belegt", "frei"]:
        home = data / case
        home.mkdir()
        script = source.replace("https://github.com/Funcry241/DepotSchlopf.git",
                                '"' + str(repo) + '"').replace("pause", "rem pause")
        if case != "abweichung":
            script = script.replace(pin, git("rev-parse", "HEAD"))
        # Ab Dienststart weder Fremdprojekt noch echte Dienste ausführen.
        script = script.replace(r'"%ROOT%\tools\beleg.rs"', 'ersatz.rs')
        script = script[:script.index("echo [4/5]")] + (
            'if not exist daten\\journal.txt goto fehler\ncall DepotSchlopf.cmd\nexit /b 0\n'
            ':falsch\n' + script.split("\n:falsch\n")[1])
        script = script.replace('cd /d "%~dp0"', 'cd /d "' + str(root) + '"')
        (home / "test.cmd").write_text(script)
        with socket.socket() as sock:
            if case == "belegt":
                sock.bind(("127.0.0.1", 47410))
                sock.listen()
            result = subprocess.run(["cmd", "/d", "/c", "test.cmd"], cwd=home,
                                    env=dict(os.environ, LOCALAPPDATA=str(home)), timeout=240)
        assert result.returncode == (0 if case == "frei" else 1)
        folder, = (home / "GPUSchlopf-Test").iterdir()
        assert (folder / "Depot/start.txt").exists() == (case == "frei")
        assert (folder / "Depot/DepotSchlopf.cmd").exists() == (case != "abweichung")
