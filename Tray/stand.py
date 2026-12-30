"""Den Quellstand nur in die Paketkopie des Dienstes eintragen."""
from pathlib import Path
import os
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
quelle = Path(sys.argv[1]).resolve()
ziel = Path(sys.argv[2]) / "wirt.blood"
if quelle == root / "blood" and (root / ".git").exists():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

    commit = git("rev-parse", "HEAD")
    if os.environ.get("GITHUB_SHA", commit) != commit:
        sys.exit("Der ausgecheckte Commit passt nicht zum angeforderten Paket.")
    if not git("status", "--porcelain", "--", "blood", "Tray"):
        text = ziel.read_text(encoding="utf-8")
        marke = "Git-Commit: unbekannt"
        if text.count(marke) != 1:
            sys.exit("Platzhalter für den Git-Commit fehlt oder ist mehrdeutig.")
        ziel.write_text(text.replace(marke, f"Git-Commit: {commit[:12]}"), encoding="utf-8")
    elif os.environ.get("GITHUB_SHA"):
        sys.exit("Geänderte Quellen im Release-Bau.")
