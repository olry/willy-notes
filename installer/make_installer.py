"""
Builds the app and target/installer/WillyNotesSetup.exe.

Needs Rust, Visual Studio with C++ and Inno Setup 6.
"""
import hashlib
import io
import json
import os
import shutil
import subprocess
import tarfile
import urllib.request
import zipfile
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
FILES = HOME / "target" / "installer" / "files"
INNO_SETUP = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Inno Setup 6" / "ISCC.exe"
RUNTIME = ["msvcp140.dll", "msvcp140_1.dll", "vcruntime140.dll", "vcruntime140_1.dll", "vcomp140.dll"]
TRANSCRIBE = ("https://github.com/handy-computer/transcribe.cpp/releases/download/v0.6.0/transcribe-native-0.6.0-windows-x86_64-cpu-vulkan.tar.gz",
              "d30604227513b5b6545544940806379b5d4e2349efd47265d4db6611cdab453f")
ONNX = ("https://github.com/microsoft/onnxruntime/releases/download/v1.28.0/onnxruntime-win-x64-1.28.0.zip", "abef733dacbe2f571547a7150b479b5cb9cc0df22f96c24983a42cadb1b4f8bc")


def download(url, expected):
    """
    Gives the bytes of a file, after checking that it is the expected one.
    """
    with urllib.request.urlopen(url) as answer:
        data = answer.read()
    if hashlib.sha256(data).hexdigest() != expected:
        raise SystemExit(f"{url} is not the expected file")
    return io.BytesIO(data)


def get_tools():
    """
    Downloads the two libraries that run the models, when they are missing.

    Newer versions of onnxruntime can send usage data to Microsoft, so do not
    change its version without checking.
    """
    transcribe = HOME / "tools" / "transcribe"
    if not transcribe.exists():
        with tarfile.open(fileobj=download(*TRANSCRIBE)) as archive:
            archive.extractall(HOME / "tools", filter="data")
        (HOME / "tools" / "transcribe-native-windows-x86_64-cpu-vulkan").rename(transcribe)
    onnx = HOME / "tools" / "onnxruntime"
    if not onnx.exists():
        with zipfile.ZipFile(download(*ONNX)) as archive:
            onnx.mkdir(parents=True)
            for name in ["lib/onnxruntime.dll", "LICENSE", "ThirdPartyNotices.txt"]:
                (onnx / Path(name).name).write_bytes(archive.read(f"onnxruntime-win-x64-1.28.0/{name}"))


def copy_libraries():
    """
    Collects the Microsoft libraries that a new PC may not have.
    """
    redist = Path(os.environ["ProgramFiles"], "Microsoft Visual Studio")
    for name in RUNTIME:
        newest = max(redist.glob(f"*/*/VC/Redist/MSVC/*/x64/*/{name}"))
        shutil.copy(newest, FILES)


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
    get_tools()
    flags = f"--remap-path-prefix={Path.home()}=home"
    subprocess.run(["cargo", "build", "--release", "--locked"], cwd=HOME, check=True, env={**os.environ, "RUSTFLAGS": flags})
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
