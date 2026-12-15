"""Prepare and build the original ExoraGram application with the Rust core."""
import argparse
import json
import os
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

from verify_interface import snapshot

ROOT = Path(__file__).resolve().parents[1]
HERE = ROOT / "ios"
LIB = "libexora_native_core.a"
MARKER = b"ExoraGram.NativeRustCore.v1\0"
BUNDLE = "dev.localgram.client"


def run(*args, **kwargs):
    return subprocess.run(list(map(str, args)), check=True, **kwargs)


def apply_once(client, patch):
    command = ["git", "apply", "--ignore-space-change"]
    if subprocess.run(command + ["--check", "--reverse", str(patch)], cwd=client,
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
        return
    run(*command, "--check", patch, cwd=client)
    run(*command, patch, cwd=client)


def prepare(client, require_submodules):
    if not client.exists():
        cmd = [sys.executable, ROOT / "bootstrap.py", "--destination", client]
        if not require_submodules:
            cmd.append("--skip-submodules")
        run(*cmd)
    pin = json.loads((ROOT / "upstream.json").read_text())["commit"]
    actual = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=client, text=True).strip()
    if actual != pin:
        raise SystemExit("The checkout does not match the pinned native client in upstream.json.")
    if require_submodules:
        run("git", "submodule", "update", "--init", "--recursive", "--depth", "1", "--jobs", "4", cwd=client)
    before = snapshot(client)
    for patch in (HERE / "native-build/dependencies.patch", HERE / "native-swift/core.patch"):
        apply_once(client, patch)
    dest = client / "ExoraRustCore"
    (dest / "include").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / "rust/native-core/include/ExoraRustCore.h", dest / "include/ExoraRustCore.h")
    for name in ("BUILD", "host.c"):
        shutil.copyfile(HERE / "native-build" / name, dest / name)
    if snapshot(client) != before:
        raise RuntimeError("Unexpected change in the native interface sources or resources.")
    print(f"Native source parity: {before[0]} files, {before[1]}", flush=True)
    return dest


def archives(dest, simulator):
    targets = [("aarch64-apple-ios", "device", "iphoneos")]
    if platform.system() == "Darwin":
        host = subprocess.check_output(["rustc", "-vV"], text=True)
        triple = re.search(r"^host: (.+)$", host, re.MULTILINE).group(1)
        if not triple.endswith("-apple-darwin"):
            raise SystemExit("Swift package tests require a matching macOS Rust host toolchain.")
        targets.append((triple, "host", "macosx"))
    if simulator:
        triple = "aarch64-apple-ios-sim" if simulator == "arm64" else "x86_64-apple-ios"
        targets.append((triple, f"sim-{simulator}", "iphonesimulator"))
    for triple, subdir, sdk in targets:
        env = os.environ.copy()
        if platform.system() == "Darwin":
            env["SDKROOT"] = subprocess.check_output(["xcrun", "--sdk", sdk, "--show-sdk-path"], text=True).strip()
        if sdk != "macosx":
            env["IPHONEOS_DEPLOYMENT_TARGET"] = "15.0"
        target_dir = ROOT / "target"
        run("cargo", "build", "--release", "--locked", "--target", triple,
            "--target-dir", target_dir, "-p", "exora-native-core", cwd=ROOT, env=env)
        path = target_dir / triple / "release" / LIB
        if MARKER not in path.read_bytes():
            raise RuntimeError(f"The compiled {triple} archive is missing the Rust ABI marker.")
        directory = dest / subdir
        directory.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=directory) as stage:
            staged = Path(stage) / LIB
            shutil.copyfile(path, staged)
            os.replace(staged, directory / LIB)
        print(f"Prepared Rust static library for {triple}", flush=True)


def build_env():
    env = os.environ.copy()
    keys = ("TELEGRAM_API_ID", "TELEGRAM_API_HASH")
    private = ROOT / "_build/private/telegram.json"
    if not any(env.get(key) for key in keys) and private.exists():
        data = json.loads(private.read_text(encoding="utf-8-sig"))
        env.update({key: str(data[key]) for key in keys})
    if not all(env.get(key) for key in keys):
        raise SystemExit("Telegram build credentials are missing from the environment and _build/private/telegram.json.")
    env["LOCALGIFTS_BUNDLE_ID"] = BUNDLE
    return env


def export(source, output):
    with zipfile.ZipFile(source) as ipa:
        plists = [n for n in ipa.namelist() if re.fullmatch(r"Payload/[^/]+\.app/Info\.plist", n)]
        if len(plists) != 1:
            raise RuntimeError("Expected one native app in the device IPA.")
        info = plistlib.loads(ipa.read(plists[0]))
        if info.get("CFBundleIdentifier") != BUNDLE or info.get("LocalGiftsEnabled") is not True:
            raise RuntimeError("The archive does not identify the original ExoraGram client and features.")
        binary = plists[0].rsplit("/", 1)[0] + "/" + info["CFBundleExecutable"]
        core = plists[0].rsplit("/", 1)[0] + "/Frameworks/TelegramCoreFramework.framework/TelegramCoreFramework"
        if MARKER not in ipa.read(binary) and (core not in ipa.namelist() or MARKER not in ipa.read(core)):
            raise RuntimeError("The archived native app is missing the linked Rust core.")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as stage:
        staged = Path(stage) / output.name
        shutil.copyfile(source, staged)
        os.replace(staged, output)
    print(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", type=Path, default=ROOT / "client")
    parser.add_argument("--build-number", type=int, default=10)
    parser.add_argument("--output", type=Path, default=ROOT / "artifacts/ExoraGram-Rust.ipa")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare-only", action="store_true", help="Apply the native model and build integration.")
    mode.add_argument("--rust-only", action="store_true", help="Also compile the Rust libraries, then stop before Bazel.")
    parser.add_argument("--simulator", choices=("arm64", "x86_64"), help="Also prepare a library for this iOS simulator CPU.")
    args = parser.parse_args()
    build_ipa = not (args.prepare_only or args.rust_only)
    if build_ipa and platform.system() != "Darwin":
        parser.error("The native IPA requires macOS and Xcode 27.1. --rust-only also works from a cross toolchain.")
    if args.build_number < 1:
        parser.error("Build number must be positive.")
    client = args.client.resolve()
    dest = prepare(client, require_submodules=build_ipa)
    if args.prepare_only:
        return
    archives(dest, args.simulator)
    if build_ipa:
        run(sys.executable, client / "LocalGifts/build_ipa.py", "--build-number", args.build_number,
            cwd=client, env=build_env())
        export(client / "LocalGifts/artifacts/ExoraGram-unsigned.ipa", args.output)


if __name__ == "__main__":
    main()
