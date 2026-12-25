"""Windows: echter Git-Abruf aus lokalem Testrepo, ohne GPU oder Depot."""
from pathlib import Path
import os
import subprocess
import tempfile

source = Path("Papierlauf.cmd").read_text(encoding="ascii")
pin = "d60748b08bf9e4bf326e301d2ee923d28e023326"
with tempfile.TemporaryDirectory(prefix="Papier Test ") as tmp:
    root = Path(tmp)
    repo = root / "origin"
    repo.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, text=True).strip()

    git("init", "-q")
    (repo / "DepotSchlopf.cmd").write_text("@echo gestartet>start.txt\n")
    git("add", "DepotSchlopf.cmd")
    git("-c", "user.name=Test", "-c", "user.email=test@example.org",
        "commit", "-qm", "Test")
    git("update-ref", "refs/pull/798/head", "HEAD")
    fake = root / "target/release"
    fake.mkdir(parents=True)
    (fake / "gpuschlopf.exe").touch()
    for ok in (False, True):
        data = root / str(ok)
        data.mkdir()
        script = source.replace("https://github.com/Funcry241/DepotSchlopf.git",
                                '"' + str(repo) + '"')
        script = script.replace('"%GPU%" --bilanz', '(echo bilanz)>>bilanz.txt')
        script = script.replace('start "DepotSchlopf Papierpruefung"', 'start "" /wait')
        script = script.replace("choice /c JN /m", "echo").replace("pause", "rem pause")
        script = script.replace('if not "%errorlevel%"=="1" exit /b 1', "rem bestaetigt")
        if ok:
            script = script.replace(pin, git("rev-parse", "HEAD"))
        (root / "test.cmd").write_text(script, encoding="ascii")
        result = subprocess.run(["cmd", "/d", "/c", "test.cmd"], cwd=root,
                                env=dict(os.environ, LOCALAPPDATA=str(data)), timeout=30)
        assert result.returncode == (0 if ok else 1)
        folder, = (data / "GPUSchlopf-Test").iterdir()
        assert folder.name.startswith("Depot-798-")
        assert (folder / "start.txt").exists() == ok
        if ok:
            assert (folder / "bilanz.txt").read_text().splitlines() == ["bilanz"] * 2
        else:
            assert not (folder / "bilanz.txt").exists()
            assert not (folder / "DepotSchlopf.cmd").exists()
