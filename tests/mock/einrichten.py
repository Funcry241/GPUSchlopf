"""Windows: Einrichtung, Ablösung, Aktualisierung und Rückfall mit simulierten Karten.

Aufruf: einrichten.py ORDNER_MIT_TESTPAKET. Der Dienst darin liest den Treiberordner
aus GPUSCHLOPF_TEST_ROOT. Der Benutzerordner ist ein Testordner."""
from pathlib import Path
import os
import shutil
import struct
import subprocess
import sys
import time
import winreg

paket = Path(sys.argv[1]).resolve()
tmp = Path(os.environ["RUNNER_TEMP"]) / "einrichten"
heim = tmp / "Benutzer mit Leerzeichen"
heim.mkdir(parents=True)
env = dict(os.environ, LOCALAPPDATA=str(heim))
ziel = heim / "Programs/GpuSchlopf"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"


def zip(name, ersatz=None):
    ordner = tmp / name
    shutil.copytree(paket, ordner)
    if ersatz:
        shutil.copyfile(ersatz, ordner / "gpuschlopf.exe")
    return shutil.make_archive(str(tmp / name), "zip", ordner)


def start(name, *mehr, warten=True):
    p = subprocess.Popen(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                          Path("Tray/einrichten.ps1").resolve(), "-Paket", tmp / f"{name}.zip", "-Fassung", name, *mehr],
                         env=env)
    return p.wait(150) if warten else p


def frage(*args):
    return subprocess.run([ziel / "gpuschlopf.exe", *args], env=env, timeout=10,
                          stdout=subprocess.PIPE).returncode


def dienste():
    r = subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                        "Get-CimInstance Win32_Process -Filter \"Name='gpuschlopf.exe' OR Name='GpuSchlopf-Tray.exe'\" |"
                        " ForEach-Object { $_.CommandLine }"], stdout=subprocess.PIPE, text=True)
    print(r.stdout, flush=True)
    return [z for z in r.stdout.splitlines() if z.strip()]


def autostart(wert=None):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, RUN) as k:
        if wert:
            winreg.SetValueEx(k, "GPUSchlopf-Tray", 0, winreg.REG_SZ, wert)
        return winreg.QueryValueEx(k, "GPUSchlopf-Tray")[0]


for n in ("eins", "zwei"):
    zip(n)
# „defekt“ läuft gar nicht. „stumm“ löst den bisherigen Dienst ab, der eigene startet nie.
zip("defekt", Path(os.environ["SystemRoot"]) / "System32/where.exe")
(tmp / "stumm.c").write_text(
    '#include <windows.h>\n#include <stdlib.h>\n#include <string.h>\nint main(int n, char **a) {'
    ' if (n < 3 || strcmp(a[1], "--abloesen")) return 3;'
    ' return !TerminateProcess(OpenProcess(PROCESS_TERMINATE, 0, atoi(a[2])), 0); }\n')
subprocess.run(["clang", "stumm.c", "-o", "stumm.exe"], cwd=tmp, check=True)
zip("stumm", tmp / "stumm.exe")

# Ein bisheriger Konsolendienst mit belegtem Platz läuft schon, der alte Autostart zeigt woanders hin.
autostart('"C:\\alt\\GPUSchlopf-Tray.exe"')
alt = subprocess.Popen([paket / "gpuschlopf.exe", "--dienst"], env=env)
adresse = heim / ".gpuschlopf/adresse"
for _ in range(200):
    if adresse.exists() and adresse.read_text():
        break
    time.sleep(0.05)
platz = open(rf"\\.\pipe\{adresse.read_text()}", "r+b", buffering=0)
for f in ([0, 4], [10, 1, 1000]):
    platz.write(struct.pack("<8Q", *f, *[0] * (8 - len(f))))
    r = struct.unpack("<8Q", platz.read(64))
assert r[0] == 0, r
p = start("eins", warten=False)
time.sleep(12)
assert p.poll() is None and alt.poll() is None, "Belegter Dienst wurde abgelöst"
platz.close()
assert p.wait(120) == 0
alt.wait(5)
assert frage("--status-v1", "1") == 0
assert len(dienste()) == 2
assert (ziel / "vcruntime140.dll").exists()
assert autostart() == f'"{ziel}\\GpuSchlopf-Tray.exe"', autostart()

# Gleiche Fassung: nichts tun. Neue Fassung: ersetzen. Defekte Fassung: zurück und merken.
assert start("eins") == 0
assert start("zwei") == 0
assert (ziel / "VERSION").read_text().strip() == "zwei"
for n in ("defekt", "stumm"):
    assert start(n) == 1
    assert (ziel / "VERSION").read_text().strip() == "zwei"
    assert frage("--status-v1", "1") == 0
    assert start(n) == 0

# Windows-Anmeldung: Der Autostart ruft erst das Skript, das danach die Oberfläche startet.
subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                "Stop-Process -Name GpuSchlopf-Tray,gpuschlopf -Force; Start-Sleep 1"], check=False)
assert not dienste()
subprocess.Popen(autostart(), env=env)
for _ in range(60):
    time.sleep(1)
    if frage("--status-v1", "1") == 0:
        break
liste = dienste()
assert any("--gestartet" in z for z in liste) and any("--host" in z for z in liste), liste
subprocess.run(["powershell.exe", "-NoProfile", "-Command",
                "Stop-Process -Name GpuSchlopf-Tray,gpuschlopf -Force"], check=False)
print("Einrichtung geprüft")
