"""Isolierte Windows-Prüfung der echten Programmdatei mit einer Ersatzbibliothek für NVML."""
from pathlib import Path
import os
import subprocess
import tempfile

root = Path.cwd()
exe = root / "target/release/gpuschlopf.exe"

with tempfile.TemporaryDirectory() as tmp:
    dll = Path(tmp).resolve() / "NVIDIA Corporation/NVSMI/nvml.dll"
    dll.parent.mkdir(parents=True)
    subprocess.run(["rustc", "--edition", "2021", "--crate-type", "cdylib", "-O",
                    "tests/mock/nvml.rs", "-o", dll], check=True)
    # Der Suchpfad des Treibers gilt nur für die hier gestarteten Prozesse.
    env = {k: v for k, v in os.environ.items() if k.lower() != "programfiles"}
    env["ProgramFiles"] = str(dll.parents[2])
    result = subprocess.run([exe], env=env, input="reserviere A 01 6000\nfrei A\nq\n".encode(),
                            stdout=subprocess.PIPE, timeout=30)
    text = result.stdout.decode("utf-8")
    print(text, flush=True)
    result.check_returncode()
    for field in ("Test A", "Test B", "8192 MiB", "24576 MiB", "Temperatur –", "physisch", "NUMA",
                  "L1", "RAM beim Start", "Gen2 x8", "Gen3 x16", "Vorgemerkt", "Freigegeben"):
        if field not in text:
            raise RuntimeError(f"Fehlt in der Anzeige: {field}")
    subprocess.run([root / "target/debug/examples/pruefung.exe", exe], check=True, env=env, timeout=100)
    # Start, Statusabfrage, Bilanz und zweiter Start wie beim Benutzer.
    env["LOCALAPPDATA"] = tmp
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
            subprocess.run([exe, "--bilanz"], env=env, check=True, timeout=10)
            zweiter = subprocess.run([exe, "--dienst"], env=env, timeout=10)
            if zweiter.returncode != 3:
                raise RuntimeError(f"Zweiter Start: {zweiter.returncode}")
        finally:
            dienst.kill()
