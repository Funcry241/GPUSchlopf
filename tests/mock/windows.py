"""Isolierte Windows-Prüfung des Programms mit einer Ersatzbibliothek für NVML."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

root = Path.cwd()
exe = root / "target/mock/gpuschlopf.exe"

with tempfile.TemporaryDirectory() as tmp:
    dll = Path(tmp).resolve() / "NVIDIA Corporation/NVSMI/nvml.dll"
    dll.parent.mkdir(parents=True)
    subprocess.run(["rustc", "--edition", "2021", "--crate-type", "cdylib", "-O",
                    "tests/mock/nvml.rs", "-o", dll], check=True)
    # Windows setzt ProgramFiles in jedem Prozess selbst. Nur diese Testkopie
    # liest den Ordner aus einer anderen Variable, der reguläre Bau bleibt unverändert.
    quelle = Path(tmp) / "blood"
    shutil.copytree(root / "blood", quelle)
    karten = quelle / "karten.blood"
    text = karten.read_text(encoding="utf-8")
    if text.count('"ProgramFiles"') != 1:
        raise RuntimeError("Treiberpfad geändert")
    karten.write_text(text.replace('"ProgramFiles"', '"GPUSCHLOPF_TEST_ROOT"'), encoding="utf-8", newline="\n")
    exe.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cmd", "/d", "/c", "blood", "build", "gpuschlopf.main", "-o", exe], cwd=quelle, check=True)
    env = dict(os.environ, GPUSCHLOPF_TEST_ROOT=str(dll.parents[2]))
    result = subprocess.run([exe], env=env, input="reserviere A 01 6000\nfrei A\nq\n".encode(),
                            stdout=subprocess.PIPE, timeout=30)
    text = result.stdout.decode("utf-8")
    print(text, flush=True)
    result.check_returncode()
    for field in ("GpuSchlopf r24", "Test A", "Test B", "8192 MiB", "24576 MiB", "Temperatur –", "physisch", "NUMA",
                  "L1", "RAM beim Start", "Gen2 x8", "Gen3 x16", "Vorgemerkt", "Freigegeben"):
        if field not in text:
            raise RuntimeError(f"Fehlt in der Anzeige: {field}")
    subprocess.run([root / "target/debug/examples/pruefung.exe", exe], check=True, env=env, timeout=100)
    # Start, Statusabfrage, Bilanz und zweiter Start wie beim Benutzer.
    env["LOCALAPPDATA"] = tmp
    if subprocess.run([exe, "--revision"], env=env, timeout=10).returncode != 24:
        raise RuntimeError("Revision")
    zeitbuch = Path(tmp) / ".gpuschlopf" / "zeitbuch"
    zeitbuch.parent.mkdir(exist_ok=True)
    vorher = b"91 1000 85001\nT 91 85001 181001\n"
    zeitbuch.write_bytes(vorher)
    with subprocess.Popen([exe, "--dienst"], env=env) as dienst:
        try:
            for _ in range(200):
                if (Path(tmp) / ".gpuschlopf/adresse").exists():
                    break
                dienst.poll()
                if dienst.returncode is not None:
                    raise RuntimeError(f"Dienst endet mit {dienst.returncode}")
                subprocess.run(["ping", "-n", "1", "127.0.0.1"], stdout=subprocess.DEVNULL)
            status = subprocess.run([exe, "--status-v1", "7"], env=env, check=True, timeout=10,
                                    stdout=subprocess.PIPE).stdout.decode("utf-8")
            print(status, flush=True)
            if '"zustand":"bereit"' not in status:
                raise RuntimeError("Status")
            for mode in ("--status", "--abgleichen"):
                subprocess.run([exe, mode], env=env, check=True, timeout=10)
            if zeitbuch.read_bytes() != vorher:
                raise RuntimeError("Abgleich hat das r24-Zeitbuch verändert")
            subprocess.run([exe, "--bilanz"], env=env, check=True, timeout=10)
            zweiter = subprocess.run([exe, "--dienst"], env=env, timeout=10)
            if zweiter.returncode != 3:
                raise RuntimeError(f"Zweiter Start: {zweiter.returncode}")
        finally:
            dienst.kill()
    subprocess.run([sys.executable, "-X", "utf8", root / "tests/mock/wirt.py", exe], check=True, env=env, timeout=100)
    # Nur die unveränderten Release-Quellen dürfen den Commit tragen.
    if os.environ.get("GITHUB_SHA"):
        probe = Path(tmp) / "stand"
        probe.mkdir()
        shutil.copy(root / "blood/wirt.blood", probe)
        subprocess.run([sys.executable, root / "Tray/stand.py", root / "blood", probe], check=True)
        assert "Git-Commit: " + os.environ["GITHUB_SHA"][:12] in (probe / "wirt.blood").read_text(encoding="utf-8")
    test = root / "target/mock/paket"
    subprocess.run(["cmd", "/d", "/c", root / "Tray/paket.cmd", quelle, test], check=True)
    subprocess.run([sys.executable, "-X", "utf8", root / "tests/mock/einrichten.py", test, exe], check=True, env=env, timeout=1200)
