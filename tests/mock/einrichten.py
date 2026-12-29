"""Windows: Einrichtung, Ablösung, Aktualisierung und Rückfall mit simulierten Karten.

Aufruf: einrichten.py ORDNER_MIT_TESTQUELLEN BISHERIGER_DIENST. Beide lesen den
Treiberordner aus GPUSCHLOPF_TEST_ROOT. Jede Fassung wird wie beim Benutzer gebaut."""
from pathlib import Path
import json
import os
import shutil
import struct
import subprocess
import sys
import time
import urllib.request
import winreg

paket = Path(sys.argv[1]).resolve()
bisher = Path(sys.argv[2]).resolve()
tmp = Path(os.environ["RUNNER_TEMP"]) / "einrichten"
heim = tmp / "Benutzer mit Leerzeichen"
bau = tmp / "Bau für Müller"
heim.mkdir(parents=True)
bau.mkdir()
env = dict(os.environ, LOCALAPPDATA=str(heim), TEMP=str(bau), TMP=str(bau))
ziel = heim / "Programs/GpuSchlopf"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"


def zip(name, alt=None, neu=None):
    ordner = tmp / name
    shutil.copytree(paket, ordner)
    if alt:
        main = ordner / "blood/main.blood"
        text = main.read_text(encoding="utf-8")
        assert text.count(alt) == 1
        main.write_text(text.replace(alt, neu), encoding="utf-8", newline="\n")
    return shutil.make_archive(str(tmp / name), "zip", ordner)


def start(name, *mehr, warten=True, ausgabe=None):
    p = subprocess.Popen(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                          Path("Tray/einrichten.ps1").resolve(), "-Paket", tmp / f"{name}.zip", "-Fassung", name, *mehr],
                         env=env, stdout=ausgabe)
    return p.wait(300) if warten else p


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


for n in ("eins", "zwei", "drei"):
    zip(n)
# „defekt“ lässt sich nicht bauen. „stumm“ löst den bisherigen Dienst ab, der eigene startet nie.
zip("defekt", "pub fn main() -> u8", "pub fn main() -> Fehlt")
zip("stumm", 'if a == "--dienst" ||', 'if a == "--host" { return 3 }\n            if a == "--dienst" ||')

# Ein bisheriger Konsolendienst mit belegtem Platz läuft schon, der alte Autostart zeigt woanders hin.
autostart('"C:\\alt\\GPUSchlopf-Tray.exe"')
alt = subprocess.Popen([bisher, "--dienst"], env=env)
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
log = tmp / "log.txt"
p = start("eins", warten=False, ausgabe=log.open("wb"))
for _ in range(300):
    if b"Gerade h" in log.read_bytes():
        break
    time.sleep(1)
time.sleep(5)
assert p.poll() is None and alt.poll() is None, "Belegter Dienst wurde abgelöst"
platz.close()
r = p.wait(120)
print(log.read_text(encoding="utf-8", errors="replace"), flush=True)
assert r == 0
alt.wait(5)
assert frage("--status-v1", "1") == 0
assert len(dienste()) == 2
assert (ziel / "vcruntime140.dll").exists() and (ziel / "PROZESSOR").read_text(encoding="utf-8-sig").strip()
assert not list(bau.glob("gpuschlopf-*"))
assert autostart() == f'"{ziel}\\GpuSchlopf-Tray.exe"', autostart()

# Gleiche Fassung: nichts tun. Neue Fassung: ersetzen. Defekte Fassung: zurück und merken.
assert start("eins") == 0
assert start("zwei") == 0
assert (ziel / "VERSION").read_text().strip() == "zwei"
for n in ("defekt", "stumm"):
    assert start(n) == 1
    assert (ziel / "VERSION").read_text().strip() == "zwei"
    assert frage("--status-v1", "1") == 0
    assert start(n, "-Anmeldung") == 0
    assert (ziel / "VERSION").read_text().strip() == "zwei"

# Eine neue Fassung bei der Anmeldung wird still gebaut und übernommen.
assert start("drei", "-Anmeldung") == 0
assert (ziel / "VERSION").read_text().strip() == "drei"
assert frage("--status-v1", "1") == 0

# Die echte neueste Fassung von GitHub gehört nicht in diesen Test, deshalb gilt sie als gesperrt.
try:
    with urllib.request.urlopen("https://api.github.com/repos/Funcry241/GpuSchlopf/releases/latest", timeout=10) as antwort:
        (ziel / "gesperrt").write_text(json.load(antwort)["tag_name"])
except OSError as e:
    print(e, flush=True)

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
