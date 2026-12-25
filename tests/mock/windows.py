"""Isolated Windows CI fixture. Neither subprocess is installed or published."""
from pathlib import Path
import os
import subprocess
import tempfile
import shutil

root = Path.cwd()
old = root / "target/basis-build/tuned/gpuschlopf.exe"
new = root / "target/current-build/release/gpuschlopf.exe"
bench = root / "target/release/examples/vergleich.exe"

with tempfile.TemporaryDirectory() as tmp:
    dll = Path(tmp).resolve() / "NVIDIA Corporation/NVSMI/nvml.dll"
    dll.parent.mkdir(parents=True)
    subprocess.run(["rustc", "--edition", "2021", "--crate-type", "cdylib", "-O",
                    "tests/mock/nvml.rs", "-o", dll], check=True)
    print("Mock", dll, dll.stat().st_size, flush=True)
    env = os.environ.copy()
    env["GPUSCHLOPF_TEST_ROOT"] = str(dll.parents[2])
    # Isolate test builds. Production code never reads this variable.
    current = root / "target/current"
    current.mkdir()
    for file in ("Cargo.toml", "Cargo.lock"):
        shutil.copy(root / file, current / file)
    shutil.copytree(root / "src", current / "src")
    for path, profile, target in [(root / "target/alt","tuned","basis-build"), (current,"release","current-build")]:
        win = path / "src/win.rs"
        source = win.read_bytes()
        original = b'var_os("ProgramFiles")'
        if source.count(original) != 1:
            raise RuntimeError("Driver search path changed")
        win.write_bytes(source.replace(original, b'var_os("GPUSCHLOPF_TEST_ROOT")'))
        subprocess.run(["cargo", "build", "--manifest-path", path / "Cargo.toml",
                        "--locked", "--profile", profile, "--target-dir", root / "target" / target],
                       check=True)
    for exe in (old, new):
        result = subprocess.run([exe, "--ohne-pause"], env=env, input=b"",
                                stdout=subprocess.PIPE, timeout=30)
        text = result.stdout.decode("utf-8")
        print(text, flush=True)
        result.check_returncode()
        for field in ("Test A", "Test B", "8192 MiB", "24576 MiB", "Temperatur –"):
            if field not in text:
                raise RuntimeError(f"{exe}: missing {field}")
    for field in ("physisch", "NUMA", "L1", "RAM beim Start", "Gen2 x8", "Gen3 x16"):
        if field not in text:
            raise RuntimeError(f"r4: missing {field}")
    subprocess.run([bench, old, new], check=True, env=env, timeout=120)
    subprocess.run([root / "target/release/examples/pruefung.exe", new], check=True, env=env, timeout=100)
