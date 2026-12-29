"""Prüft die Blood-Modelle und spielt Grenzfälle am Blood-Dienst nach."""
from pathlib import Path
import os
import subprocess


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def dienst():
    programm = ROOT / "target" / "blood" / ("probe.exe" if os.name == "nt" else "probe")
    programm.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["blood", "build", "gpuschlopf.probe.main", "-o", programm],
                   cwd=ROOT / "blood", check=True)
    subprocess.run(["cargo", "test", "--locked", "--offline", "--test", "tentakel"],
                   cwd=ROOT, check=True)


if __name__ == "__main__":
    subprocess.run(
        ["blood", "--frozen", "test", "--offline", "--engine", "vm"],
        cwd=HERE, check=True, env={**os.environ, "BLOOD_NO_VERDICT_CACHE": "1"},
    )
    dienst()
