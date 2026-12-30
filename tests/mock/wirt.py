"""Hintergrundprozess des Symbols neben der Uhr: Meldungen, Belegung, Beenden, Ablösung."""
from pathlib import Path
import os
import queue
import socket
import struct
import subprocess
import sys
import tempfile
import threading

exe = Path(sys.argv[1]).resolve()
WIN = os.name == "nt"


class Leitung:
    def __init__(self, dir, gruss):
        name = (dir / "adresse").read_text()
        if WIN:
            self.f = open(rf"\\.\pipe\{name}", "r+b", buffering=0)
        else:
            s = socket.socket(socket.AF_UNIX)
            s.connect("\0" + name)
            self.f = s.makefile("rwb", buffering=0)
            s.close()
        self.gruss = self.ruf(gruss)

    def ruf(self, f):
        self.f.write(struct.pack("<8Q", *f, *[0] * (8 - len(f))))
        b = b""
        while len(b) < 64:
            b += self.f.read(64 - len(b)) or sys.exit("Dienst legt auf")
        return struct.unpack("<8Q", b)


class Wirt:
    def __init__(self, env):
        self.p = subprocess.Popen([exe, "--host"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.q = queue.Queue()
        threading.Thread(target=self.lesen, daemon=True).start()

    def lesen(self):
        for z in self.p.stdout:
            self.q.put(z.decode("utf-8").rstrip())

    def sagen(self, c):
        self.p.stdin.write(c)
        self.p.stdin.flush()

    def warten(self, anfang):
        while True:
            z = self.q.get(timeout=10)
            print(z, flush=True)
            if z.startswith(anfang):
                return z


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    env = dict(os.environ, HOME=tmp, LOCALAPPDATA=tmp)
    dir = Path(tmp) / ".gpuschlopf"
    frei = lambda: subprocess.run([exe, "--belegt"], env=env, timeout=10).returncode == 0
    assert frei()
    w = Wirt(env)
    z = w.warten("S1 ")
    assert "|40 °C · 512 / 8192 MiB · PCI 00000001|– °C · 512 / 24576 MiB · PCI 00000002" in z, z
    stand = "||Dienst: r24 · Blood|Git-Commit: unbekannt"
    assert z.endswith(stand), z
    w.sagen(b"R")
    assert w.warten("A1 ").endswith(stand)
    zweiter = subprocess.run([exe, "--host"], env=env, timeout=10, stdout=subprocess.PIPE)
    assert zweiter.returncode == 3 and zweiter.stdout.decode("utf-8").startswith("EGpuSchlopf läuft bereits")

    # Ein Platz und danach ein TENTAKEL-Auftrag halten den Dienst fest.
    for gruss, platz in [([0, 4], [10, 1, 1000]), ([0, 5, 1, 1], [21, 7, 9, 91, 1000])]:
        l = Leitung(dir, gruss)
        r = l.ruf(platz)
        assert r[0] == 0, r
        w.warten("S3 ")
        assert not frei()
        w.sagen(b"Q")
        w.warten("B")
        assert w.p.poll() is None
        l.ruf([26, 7, 9, 0, l.gruss[3]]) if gruss[1] == 5 else None
        l.f.close()
        w.warten("S1 ")
        assert frei()
    w.sagen(b"Q")
    assert w.p.wait(10) == 0

    # Verschwindet das Symbol, arbeitet der Dienst bis zur letzten Freigabe weiter.
    w = Wirt(env)
    w.warten("S1 ")
    l = Leitung(dir, [0, 4])
    assert l.ruf([10, 1, 1000])[0] == 0
    w.warten("S3 ")
    w.p.stdin.close()
    try:
        w.p.wait(0.5)
        sys.exit("Dienst endet trotz Zusage")
    except subprocess.TimeoutExpired:
        pass
    l.f.close()
    assert w.p.wait(10) == 0
print("Hintergrundprozess geprüft")
