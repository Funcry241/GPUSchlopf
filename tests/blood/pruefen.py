"""Prüft die Blood-Modelle und spielt Grenzfälle am isolierten Rust-Kern nach."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def rust():
    # r21 ist eingefroren. Nur die temporäre Kopie sieht die zusätzlichen Tests.
    with tempfile.TemporaryDirectory(prefix="tentakel-") as tmp:
        project = Path(tmp)
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(ROOT / name, project / name)
        shutil.copytree(ROOT / "src", project / "src")
        folder = project / "src" / "tentakel"
        shutil.copyfile(HERE / "gegenprobe.rs", folder / "gegenprobe.rs")
        with (folder / "tests.rs").open("a", encoding="utf-8") as tests:
            tests.write('\n#[path = "gegenprobe.rs"]\nmod gegenprobe;\n')
        subprocess.run(["cargo", "test", "--locked", "--offline", "--lib"],
                       cwd=project, check=True)


if __name__ == "__main__":
    subprocess.run(
        ["blood", "--frozen", "test", "--offline", "--engine", "vm"],
        cwd=HERE, check=True, env={**os.environ, "BLOOD_NO_VERDICT_CACHE": "1"},
    )
    rust()
