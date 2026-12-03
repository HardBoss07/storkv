"""Stage the native library and build a platform-tagged StorKV wheel."""

from __future__ import annotations

import argparse
import platform
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / "storkv" / "_native"

PLATFORM_TAGS = {
    ("Linux", "x86_64"): "manylinux_2_17_x86_64",
    ("Linux", "aarch64"): "manylinux_2_17_aarch64",
    ("Darwin", "x86_64"): "macosx_11_0_x86_64",
    ("Darwin", "arm64"): "macosx_11_0_arm64",
    ("Windows", "AMD64"): "win_amd64",
    ("Windows", "ARM64"): "win_arm64",
}

LIBRARY_NAMES = {
    "Windows": "storkv_ffi.dll",
    "Darwin": "libstorkv_ffi.dylib",
}
DEFAULT_LIBRARY = "libstorkv_ffi.so"


def platform_tag() -> str:
    """Return the PEP 425 platform tag for this interpreter."""
    key = (platform.system(), platform.machine())
    if key not in PLATFORM_TAGS:
        raise SystemExit(f"unsupported platform: {key[0]} {key[1]}")
    return PLATFORM_TAGS[key]


def library_name() -> str:
    """Return the platform native library file name."""
    return LIBRARY_NAMES.get(platform.system(), DEFAULT_LIBRARY)


def locate_library(explicit: str | None) -> Path:
    """Return the native library to bundle."""
    if explicit:
        candidate = Path(explicit)
        if not candidate.is_file():
            raise SystemExit(f"library not found: {candidate}")
        return candidate
    for profile in ("release", "debug"):
        candidate = ROOT.parents[1] / "target" / profile / library_name()
        if candidate.is_file():
            return candidate
    raise SystemExit("library not found; pass --lib or build storkv-ffi first")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lib", help="path to the built storkv_ffi library")
    parser.add_argument("--plat-name", help="override the wheel platform tag")
    parser.add_argument("--out", default="dist", help="wheel output directory")
    arguments = parser.parse_args()

    NATIVE.mkdir(parents=True, exist_ok=True)
    destination = NATIVE / library_name()
    shutil.copy2(locate_library(arguments.lib), destination)
    tag = arguments.plat_name or platform_tag()
    subprocess.run(
        [
            sys.executable,
            "setup.py",
            "bdist_wheel",
            "--plat-name",
            tag,
            "--dist-dir",
            str(Path(arguments.out).resolve()),
        ],
        cwd=ROOT,
        check=True,
    )
    print(f"built wheel for {tag}")


if __name__ == "__main__":
    main()
