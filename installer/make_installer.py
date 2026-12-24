"""
Builds the app and target/installer/WillyNotesSetup.exe.

Needs Rust, Visual Studio with C++ and Inno Setup 6.
"""
import json
import os
import shutil
import subprocess
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
FILES = HOME / "target" / "installer" / "files"
INNO_SETUP = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Inno Setup 6" / "ISCC.exe"
RUNTIME = ["msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcomp140.dll"]


def copy_libraries():
    """
    Collects the Microsoft libraries that a new PC may not have.
    """
    redist = Path(os.environ["ProgramFiles"], "Microsoft Visual Studio")
    for name in RUNTIME:
        newest = max(redist.glob(f"*/*/VC/Redist/MSVC/*/x64/*/{name}"))
        shutil.copy(newest, FILES)
    shutil.copy(HOME / "target" / "release" / "DirectML.dll", FILES)


def write_licenses(packages):
    """
    Puts the licenses of the libraries inside the app in one text file.
    """
    parts = []
    for package in sorted(packages, key=lambda package: package["name"]):
        folder = Path(package["manifest_path"]).parent
        texts = [path.read_text(encoding="utf-8", errors="replace") for path in sorted(folder.iterdir())
                 if path.is_file() and path.name.lower().startswith(("license", "licence", "copying", "notice"))]
        title = f"{package['name']} {package['version']} ({package['license']}) {package['repository'] or ''}"
        parts.append("\n\n".join([title, *texts]))
    (FILES / "licenses-of-libraries.txt").write_text(("\n\n" + "=" * 80 + "\n\n").join(parts), encoding="utf-8")


def main():
    """
    Runs every step in order. The app must not contain the name of the
    builder's own folder.
    """
    flags = f"--remap-path-prefix={Path.home()}=home"
    subprocess.run(["cargo", "build", "--release"], cwd=HOME, check=True, env={**os.environ, "RUSTFLAGS": flags})
    shutil.rmtree(FILES, ignore_errors=True)
    FILES.mkdir(parents=True)
    copy_libraries()
    shutil.copy(HOME / "LICENSE", FILES / "LICENSE.txt")
    command = ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"]
    packages = json.loads(subprocess.run(command, cwd=HOME, check=True, capture_output=True).stdout)["packages"]
    app = next(package for package in packages if package["name"] == "willy-notes")
    write_licenses([package for package in packages if package is not app])
    subprocess.run([INNO_SETUP, "/Qp", f"/DAppVersion={app['version']}", HOME / "installer" / "willy-notes.iss"], check=True)


if __name__ == "__main__":
    main()
