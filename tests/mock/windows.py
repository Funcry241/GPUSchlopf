"""Isolated Windows CI fixture. Neither subprocess is installed or published."""
from pathlib import Path
import os
import subprocess
import tempfile

root = Path.cwd()
old = root / "target/basis-build/tuned/gpuschlopf.exe"
new = root / "target/release/gpuschlopf.exe"
bench = root / "target/release/examples/vergleich.exe"

with tempfile.TemporaryDirectory() as tmp:
    dll = Path(tmp).resolve() / "NVIDIA Corporation/NVSMI/nvml.dll"
    dll.parent.mkdir(parents=True)
    subprocess.run(["rustc", "--edition", "2021", "--crate-type", "cdylib", "-O",
                    "tests/mock/nvml.rs", "-o", dll], check=True)
    print("Mock", dll, dll.stat().st_size, flush=True)
    env = os.environ.copy()
    env["ProgramFiles"] = str(dll.parents[2])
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
