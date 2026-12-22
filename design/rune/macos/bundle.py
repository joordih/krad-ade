"""Build a separately identified, ad hoc signed Rune app for local macOS checks."""

import argparse
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile

from profile_roundtrip import ROOT


CLI = "krad-ade-agents"
CLIS = (CLI, "krad")
PREVIEW = "Krad Rune Preview"
PREVIEW_ID = "rune-preview"
HOST_CLIS = {
    "linux-aarch64": "aarch64-unknown-linux-musl",
    "linux-x86_64": "x86_64-unknown-linux-musl",
}


def build(release, target=None, name="krad-rune", options=("-p", "krad-rune")):
    command = ["cargo", "build", "--locked", "--message-format=json", *options]
    if target:
        command += ["--target", target]
    if release:
        command.append("--release")
    output = subprocess.check_output(command, cwd=ROOT, text=True)
    for artifact in map(json.loads, output.splitlines()):
        if artifact.get("executable") and artifact["target"]["name"] == name:
            return Path(artifact["executable"])
    raise RuntimeError(f"Cargo did not produce {name}")


def build_clis(release, target=None):
    return [build(release, target, name, ("-p", "krad-app", "--bin", name)) for name in CLIS]


def copy_licenses(resources):
    licenses = resources / "licenses"
    licenses.mkdir()
    for source in (*ROOT.glob("assets/icons/LICENSE-*.txt"), *ROOT.glob("assets/fonts/*.txt")):
        shutil.copy2(source, licenses)


def copy_host_clis(resources):
    for platform, target in HOST_CLIS.items():
        source = ROOT / "target" / target / "release" / CLI
        if source.is_file():
            destination = resources / "agents" / platform
            destination.mkdir(parents=True)
            shutil.copy2(source, destination)


def bundle(binary, clis, name=PREVIEW, identifier=PREVIEW_ID, brand=ROOT, output=None):
    assets = ROOT / "packaging/macos"
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"], cwd=ROOT)
    version = next(p["version"] for p in json.loads(metadata)["packages"] if p["name"] == "krad-rune")
    info = plistlib.loads((assets / "Info.plist").read_bytes())
    info.update(CFBundleName=name, CFBundleDisplayName=name,
                CFBundleIdentifier=info["CFBundleIdentifier"] + "." + identifier,
                CFBundleExecutable=binary.name, CFBundleVersion=version,
                CFBundleShortVersionString=version)
    directory = output or Path(tempfile.mkdtemp(prefix="rune-preview-", dir=binary.parent))
    app = directory / (name + ".app")
    if app.exists():
        raise SystemExit(f"{app} already exists; move it away first")
    contents = app / "Contents"
    executable = contents / "MacOS" / binary.name
    executable.parent.mkdir(parents=True)
    resources = contents / "Resources"
    resources.mkdir()
    shutil.copy2(binary, executable)
    commands = [shutil.copy2(cli, executable.parent) for cli in clis]
    shutil.copy2(brand / "packaging/macos" / (info["CFBundleIconFile"] + ".icns"), resources)
    copy_licenses(resources)
    copy_host_clis(resources)
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    subprocess.run(["codesign", "--force", "--sign", "-", *commands], check=True)
    subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
    subprocess.run(["codesign", "--verify", "--strict", app], check=True)
    return executable


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--target", help="Rust target triple to build for")
    parser.add_argument("--name", default=PREVIEW, help="Name of the app")
    parser.add_argument("--identifier", default=PREVIEW_ID,
                        help="Suffix of the bundle identifier, so channels install side by side")
    parser.add_argument("--brand", type=Path, default=ROOT,
                        help="Folder whose packaging/macos holds the icon of the channel")
    parser.add_argument("--output", type=Path, help="Folder that receives the app")
    options = parser.parse_args()
    binary = build(options.release, options.target)
    clis = build_clis(options.release, options.target)
    print(bundle(binary, clis, options.name, options.identifier, options.brand, options.output))
