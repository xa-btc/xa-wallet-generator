"""Build the Windows Rust app and its browser-independent local engine."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parent
NAME = "XA Wallet Generator.exe"
INTERACTIVE = sys.stdin.isatty() and sys.stdout.isatty()
def log(message, color):
    print(f"\033[{color}m{message}\033[0m" if INTERACTIVE else message, flush=True)

def run(command, cwd=ROOT):
    try:
        subprocess.run(command, cwd=cwd, check=True)
    except FileNotFoundError as error:
        raise RuntimeError(f"Cannot start {command[0]} in {cwd}: {error}") from error

def package(stage):
    runtime = stage / "wallet-runtime"
    source = ROOT / "engine"
    shutil.copytree(source, runtime, ignore=shutil.ignore_patterns("node_modules", "__pycache__", "*.pyc"))
    run(["npm.cmd", "ci", "--ignore-scripts", "--omit=dev", "--no-audit", "--no-fund"], source)
    shutil.copytree(source / "node_modules", runtime / "node_modules")
    node = shutil.which("node.exe")
    if not node:
        raise RuntimeError("Node.js with node:sqlite is required to package the engine.")
    shutil.copy2(node, runtime / "node.exe")
    node_license = Path(node).parent / "LICENSE"
    if node_license.exists():
        shutil.copy2(node_license, runtime / "NODE-LICENSE")
    shutil.copy2(ROOT / "LICENSE", runtime / "LICENSE")
    if (ROOT/"docs/licenses").is_dir():
        shutil.copytree(ROOT/"docs/licenses", runtime/"word-licenses")
    venv = ROOT / ".gpu-venv"
    interpreter = venv / "Scripts/python.exe"
    if not interpreter.exists():
        raise RuntimeError("Prepare the GPU dependencies with Setup GPU.cmd first.")
    info = json.loads(subprocess.check_output([interpreter, "-c", "import json,sys;print(json.dumps([sys.base_prefix,sys.winver]))"],text=True))
    base, version = Path(info[0]), info[1].replace(".", "")
    python = runtime / "python"
    python.mkdir()
    for name in ["python.exe", "LICENSE.txt", "python3.dll", f"python{version}.dll"]:
        shutil.copy2(base / name, python)
    for dll in base.glob("vcruntime*.dll"):
        shutil.copy2(dll, python)
    shutil.copytree(base / "DLLs", python / "DLLs")
    ignore = shutil.ignore_patterns("__pycache__", "*.pyc", "test", "tests", "site-packages", "idlelib", "tkinter", "ensurepip", "turtledemo")
    shutil.copytree(base / "Lib", python / "Lib", ignore=ignore)
    shutil.copytree(venv / "Lib/site-packages", python / "Lib/site-packages", ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "pip", "pip-*.dist-info", "tests"))
    (python / f"python{version}._pth").write_text(".\n../gpu\nLib\nDLLs\nLib/site-packages\nimport site\n",encoding="ascii")
    run([python/"python.exe", "-c", "import numpy,pyopencl,nacl.signing,coincurve,mnemonic"])
    run([runtime/"node.exe", "--no-warnings", "--input-type=module", "-e", "await import('./gpu/bridge.js'); await import('./server/saved-store.js')"], runtime)
    shutil.copy2(ROOT/"native/target/release/xa-wallet-generator.exe", stage/NAME)

def rename(source, destination):
    for attempt in range(30):
        try:
            source.rename(destination)
            return
        except PermissionError:
            if attempt == 29:
                raise
            time.sleep(0.25)

def build():
    log("Building native Rust application", "94")
    cargo = shutil.which("cargo.exe")
    if not cargo:
        cargo_home = os.environ.get("CARGO_HOME") or Path.home() / ".cargo"
        candidate = Path(cargo_home) / "bin" / "cargo.exe"
        if not candidate.is_file():
            raise RuntimeError("Cargo (cargo.exe) was not found on PATH or in the Rust installation. Install Rust with the MSVC toolchain from https://rustup.rs and the Visual Studio C++ build tools, then reopen Command Prompt.")
        cargo = str(candidate)
    os.environ["PATH"] = os.pathsep.join([str(Path(cargo).parent), os.environ.get("PATH", "")])
    if not (shutil.which("npm.cmd") and shutil.which("node.exe")):
        node_bin = Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "nodejs"
        os.environ["PATH"] += os.pathsep + str(node_bin)
    if not (shutil.which("npm.cmd") and shutil.which("node.exe")):
        raise RuntimeError("Node.js with node:sqlite and npm.cmd is required. Install Node.js with npm, then reopen Command Prompt.")
    run([cargo, "build", "--locked", "--release", "--manifest-path", str(ROOT / "native/Cargo.toml")])
    with tempfile.TemporaryDirectory(prefix=".native-stage-", dir=ROOT) as temporary:
        stage=Path(temporary)
        log("Packaging and checking the local wallet engine", "94")
        package(stage)
        previous=Path(tempfile.mkdtemp(prefix=".native-previous-",dir=ROOT))
        installed=[]
        try:
            for name in [NAME, "wallet-runtime"]:
                target=ROOT/name
                if target.exists():
                    rename(target,previous/name)
                rename(stage/name,target)
                installed.append(name)
        except OSError:
            for name in reversed(installed):
                rename(ROOT/name,stage/name)
            for item in previous.iterdir():
                rename(item,ROOT/item.name)
            previous.rmdir()
            raise
        shutil.rmtree(previous)
    log(f"Built {ROOT / NAME}", "92")

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--no-pause",action="store_true")
    options=parser.parse_args()
    result=0
    try:
        build()
    except KeyboardInterrupt:
        log("Build cancelled.", "38;5;208")
        result=130
    except Exception as error:
        log(str(error), "91")
        result=error.returncode if isinstance(error,subprocess.CalledProcessError) else 1
    if INTERACTIVE and not options.no_pause:
        try:input("Press Enter to exit...")
        except (EOFError,KeyboardInterrupt):pass
    sys.exit(result)
