"""Fingerprint the original application sources and assets around the Rust integration."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess

# These four value types are the Rust adapter boundary. Views, strings, resources,
# settings storage and every registration/chat/menu implementation remain in scope.
MODELS = {
    "submodules/TelegramCore/Sources/LocalGifts/LocalGiftsLedger.swift",
    "submodules/TelegramCore/Sources/LocalGifts/LocalGiftsMarketFilter.swift",
    "Ghostgram/GGCore/Sources/Animations/EGAnimationPolicy.swift",
    "Ghostgram/Features/Shared/Sources/Interface/EGLocalEmojiStatus.swift",
}
TREES = ("Telegram", "Ghostgram", "submodules")


def git(client, *args):
    return subprocess.check_output(["git", "-C", str(client), *args])


def included(path):
    return path not in MODELS and path.rsplit("/", 1)[-1] not in {"BUILD", "BUILD.bazel"} and not path.endswith(".bzl")


def snapshot(client: Path) -> tuple[int, str]:
    # The index already contains the canonical bytes of clean upstream files.
    # Only overlay additions and files touched by the existing mod need rehashing.
    entries = {}
    for record in git(client, "ls-files", "--stage", "-z", "--", *TREES).split(b"\0"):
        if record:
            header, name = record.split(b"\t", 1)
            mode, oid, stage = header.split()
            if stage != b"0":
                raise ValueError(f"Unmerged native source: {os.fsdecode(name)}")
            if included(os.fsdecode(name)):
                entries[os.fsdecode(name)] = oid
    names = git(client, "ls-files", "--modified", "--others", "--exclude-standard", "-z", "--", *TREES)
    changed = []
    for path in sorted({os.fsdecode(name) for name in names.split(b"\0") if name}):
        if not included(path):
            continue
        if (client / path).is_file():
            changed.append(path)
        elif not (client / path).exists():
            entries.pop(path, None)
    for start in range(0, len(changed), 30):
        batch = changed[start:start + 30]
        ids = git(client, "hash-object", "--", *batch).splitlines()
        if len(ids) != len(batch):
            raise ValueError("Could not fingerprint all native source files")
        entries.update(zip(batch, ids))
    digest = hashlib.sha256()
    for path, oid in sorted(entries.items()):
        digest.update(path.encode("utf-8") + b"\0" + oid + b"\n")
    return len(entries), digest.hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", type=Path)
    args = parser.parse_args()
    count, digest = snapshot(args.client)
    print(f"{count} native source/asset paths, SHA-256 {digest}")
