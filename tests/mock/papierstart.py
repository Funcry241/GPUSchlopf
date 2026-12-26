"""Windows: echter Git-Abruf, Cargo, Rust-Bilanztest und lokaler Depot-Ersatz."""
from pathlib import Path
import os
import subprocess
import tempfile

source = Path("Papierlauf.cmd").read_text(encoding="ascii")
pin = "a49edfb4ad0b77799f66a3cae987680b39c94a36"
root = Path.cwd()
assert pin in source
subprocess.run(["cargo", "build", "--locked", "--lib"], check=True)
with tempfile.TemporaryDirectory(prefix="Papier Test ") as tmp:
    data = Path(tmp)
    exe = data / "test.exe"
    subprocess.run(["rustc", "--edition=2021", "--test", "tools/papier.rs",
                    "--extern", "gpuschlopf=target/debug/libgpuschlopf.rlib",
                    "-L", "dependency=target/debug/deps", "-o", exe], check=True)
    subprocess.run([exe], check=True)
    repo = data / "origin"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q")
    (repo / "DepotSchlopf.cmd").write_text("@echo gestartet>start.txt\n")
    git("add", "DepotSchlopf.cmd")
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
        # Ab Journalbau weder Fremdprojekt noch echte Dienste ausführen.
        script = script[:script.index("echo [3/5]")] + (
            'cd /d "%RUN%\\Depot" || goto fehler\ncall DepotSchlopf.cmd\nexit /b 0\n'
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
