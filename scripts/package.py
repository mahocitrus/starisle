#!/usr/bin/env python3
"""Build the Gizlet OS package for the Python shared runner.

The package is ``dist/<id>-<version>-<target>-<tier>.gzl``: a deterministic ZIP
with ``manifest.json`` (Schema 3), ``CHECKSUMS`` and the app files at the
archive root. The runtime source, assets, license notices, the embedded icon
and the Store metadata referenced by ``gizlet.toml`` are shipped; caches,
tests, design material, scripts and the virtualenv never enter the archive.

Only the standard library is used (Python 3.11+ for ``tomllib``). Run it from
anywhere:

    python scripts/package.py
    .\\.venv\\Scripts\\python.exe scripts/package.py
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import tomllib
import unicodedata
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

GIZLET_OS_TARGET = "aarch64-unknown-linux-gnu"
PYTHON_RUNNER = "github.com/gizlet/runtime-python"
ENTRY = "main.py"

# Source trees the game reads at runtime. Everything below them is shipped
# except Python/tool caches and OS metadata junk.
RUNTIME_TREES = ("src", "assets")
REQUIRED_TREES = ("src",)
SKIP_DIR_NAMES = frozenset(
    {"__pycache__", ".git", ".venv", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".cache"}
)
SKIP_FILE_NAMES = frozenset({".DS_Store", "Thumbs.db"})
SKIP_FILE_SUFFIXES = (".pyc", ".pyo")

# License/attribution notices shipped beside the app (optional when absent).
NOTICE_FILES = ("LICENSE", "LICENSE.md", "LICENSE.txt", "NOTICE", "NOTICE.md", "ASSETS.md")

# Top-level gizlet.toml fields the device reads and that are copied verbatim
# into manifest.json. Store-only fields (subcategories, cover, screenshots,
# about, controls, license, links, hosted, web_play, publish, ...) are not.
COPIED_FIELDS = (
    "id",
    "name",
    "names",
    "version",
    "description",
    "descriptions",
    "color",
    "category",
    "background",
    "permissions",
)
PACKAGE_FIELDS_COPIED = ("runner", "runtimes", "args")
UNSUPPORTED_PACKAGE_FIELDS = ("payload", "rootfs", "mount_names", "assets", "settings", "capabilities")

ICON_SUFFIXES = (".png", ".jpg", ".jpeg", ".webp")
FIXED_DATETIME = (1980, 1, 1, 0, 0, 0)
FILE_MODE = 0o100644
CHUNK = 1 << 20

SAFE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]*$")


class PackagingError(Exception):
    """A user-facing packaging problem."""


# ---------------------------------------------------------------------------
# small path helpers


def is_canonical_rel(path: object) -> bool:
    """A non-empty, relative, forward-slash path with no . / .. segments."""
    return (
        isinstance(path, str)
        and 0 < len(path) <= 200
        and not path.startswith("/")
        and "\\" not in path
        and ":" not in path
        and "\0" not in path
        and all(part not in ("", ".", "..") for part in path.split("/"))
    )


def is_inside(root: Path, path: Path) -> bool:
    try:
        path.resolve().relative_to(root.resolve())
    except (OSError, ValueError):
        return False
    return True


def lookup_key(path: str) -> str:
    """Key used to reject archive names that extract to the same place."""
    return unicodedata.normalize("NFC", path).lower()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        while chunk := stream.read(CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


# ---------------------------------------------------------------------------
# project validation and input collection


def load_project(root: Path) -> dict:
    toml_path = root / "gizlet.toml"
    if not toml_path.is_file():
        raise PackagingError(f"{toml_path} is missing")
    try:
        return tomllib.loads(toml_path.read_text(encoding="utf-8"))
    except (tomllib.TOMLDecodeError, UnicodeDecodeError) as error:
        raise PackagingError(f"gizlet.toml does not parse: {error}") from None


def select_packages(spec: dict) -> tuple[list[dict], list[str]]:
    """Return the Gizlet OS packages to build and human-readable notes."""
    packages = spec.get("packages")
    if not isinstance(packages, list) or not packages:
        raise PackagingError("gizlet.toml declares no [[packages]]")
    selected: list[dict] = []
    notes: list[str] = []
    for index, package in enumerate(packages):
        if not isinstance(package, dict):
            raise PackagingError(f"packages[{index}] is not a table")
        target = package.get("target")
        if target == GIZLET_OS_TARGET:
            selected.append(package)
        else:
            notes.append(
                f"skipping package {target!r} (tier {package.get('tier')!r}): this packager only builds "
                f"{GIZLET_OS_TARGET} for the Python shared runner"
            )
    if not selected:
        raise PackagingError(f"gizlet.toml declares no {GIZLET_OS_TARGET} package to build")
    pairs = [(p.get("target"), p.get("tier")) for p in selected]
    if len(set(pairs)) != len(pairs):
        raise PackagingError("gizlet.toml declares the same target and tier more than once")
    return selected, notes


def check_manifest_inputs(spec: dict) -> list[str]:
    issues: list[str] = []
    if spec.get("kind", "app") != "app":
        issues.append('gizlet.toml must have kind = "app" for this packager')
    if spec.get("category", "game") != "game":
        issues.append("gizlet.toml must have category = \"game\" for this packager")
    platform = spec.get("platform")
    if platform is not None and platform != "native":
        issues.append('gizlet.toml must have platform = "native" (or omit it) for this packager')
    if "runtime" in spec and spec["runtime"] != 1:
        issues.append("gizlet.toml runtime must be 1 when present")
    if spec.get("assets"):
        issues.append("[[assets]] shared asset packs are not supported by this packager")
    for field in ("id", "name", "version"):
        value = spec.get(field)
        if not isinstance(value, str) or not value.strip():
            issues.append(f"gizlet.toml needs a non-empty string {field!r}")
    for field in ("id", "version"):
        value = spec.get(field)
        if isinstance(value, str) and value and not SAFE_NAME.fullmatch(value):
            issues.append(f"gizlet.toml {field} {value!r} is not safe to use in a package file name")
    return issues


def check_package_inputs(package: dict) -> list[str]:
    issues: list[str] = []
    target, tier = package.get("target"), package.get("tier")
    if target != GIZLET_OS_TARGET:
        issues.append(f"package target {target!r} is not {GIZLET_OS_TARGET}")
    if tier not in ("lite", "full"):
        issues.append(f"package tier {tier!r} must be 'lite' or 'full'")
    if package.get("runner") != PYTHON_RUNNER:
        issues.append(f"package runner must be {PYTHON_RUNNER!r}, got {package.get('runner')!r}")
    if package.get("entry") != ENTRY:
        issues.append(f"package entry must be {ENTRY!r} for this packager, got {package.get('entry')!r}")
    for field in UNSUPPORTED_PACKAGE_FIELDS:
        if field in package:
            issues.append(f"package.{field} is not supported by this packager")
    for field in ("runtimes", "args"):
        if field in package and not isinstance(package[field], list):
            issues.append(f"package.{field} must be a list")
    return issues


def resolve_listing_files(root: Path, spec: dict) -> tuple[dict[str, Path], list[str]]:
    """Validate every repository file referenced by gizlet.toml.

    Returns ``(roles, issues)`` where roles maps a description such as
    ``icon``, ``cover``, ``screenshots[0]`` or ``about.en`` to its source path.
    The icon is mandatory: it is embedded in the package. Other listing files
    are checked whenever they are declared.
    """
    roles: dict[str, Path] = {}
    issues: list[str] = []

    def check(role: str, value: object) -> None:
        if not isinstance(value, str) or not value.strip():
            issues.append(f"gizlet.toml {role} must be a non-empty repository path")
            return
        if not is_canonical_rel(value):
            issues.append(f"gizlet.toml {role} {value!r} is not a canonical relative repository path")
            return
        source = root / value
        if not source.is_file():
            issues.append(f"gizlet.toml references {value} (as {role}), but that file is missing")
            return
        if not is_inside(root, source):
            issues.append(f"gizlet.toml {role} {value!r} resolves outside the repository")
            return
        roles[role] = source

    icon = spec.get("icon")
    if not isinstance(icon, str) or not icon.strip():
        issues.append(
            "gizlet.toml has no `icon`; a Store-listed Gizlet package needs a square PNG/JPEG/WebP icon "
            "embedded in the .gzl (for example icon = \"store/icon.png\")"
        )
    else:
        check("icon", icon)
        if Path(icon).suffix.lower() not in ICON_SUFFIXES:
            issues.append(
                f"gizlet.toml icon {icon!r} must be a .png, .jpg/.jpeg or .webp image to embed as icon.<ext>"
            )

    for field in ("cover", "pattern"):
        if field in spec:
            check(field, spec[field])

    screenshots = spec.get("screenshots", [])
    if not isinstance(screenshots, list):
        issues.append("gizlet.toml screenshots must be a list of repository paths")
    else:
        for index, shot in enumerate(screenshots):
            check(f"screenshots[{index}]", shot)

    about = spec.get("about", {})
    if not isinstance(about, dict):
        issues.append("gizlet.toml [about] must map language tags to Markdown paths")
    else:
        for language, page in about.items():
            check(f"about.{language}", page)

    return roles, issues


def add_payload(
    payload: dict[str, Path], seen: dict[str, str], arcname: str, source: Path, issues: list[str]
) -> None:
    if not is_canonical_rel(arcname):
        issues.append(f"refusing unsafe package path {arcname!r}")
        return
    if arcname in ("manifest.json", "CHECKSUMS"):
        issues.append(f"{source} collides with the reserved root file {arcname}")
        return
    key = lookup_key(arcname)
    previous = seen.get(key)
    if previous is not None:
        if previous == arcname and payload.get(arcname) == source:
            return
        issues.append(f"package path collision: {arcname!r} and {previous!r} (from {source})")
        return
    seen[key] = arcname
    payload[arcname] = source


def collect_payload(
    root: Path, spec: dict, listing: dict[str, Path]
) -> tuple[dict[str, Path], str, list[str]]:
    """Collect archive path -> source file. Returns (payload, icon path, issues)."""
    payload: dict[str, Path] = {}
    seen: dict[str, str] = {}
    issues: list[str] = []

    def add(arcname: str, source: Path) -> None:
        add_payload(payload, seen, arcname, source, issues)

    # The entry must be at the archive root.
    entry_path = root / ENTRY
    if not entry_path.is_file():
        issues.append(f"{ENTRY} is missing from the repository root; the runner entry cannot be packaged")
    elif entry_path.is_symlink():
        issues.append(f"refusing symbolic link {ENTRY} in the package")
    else:
        add(ENTRY, entry_path)

    for tree in RUNTIME_TREES:
        base = root / tree
        if not base.exists():
            if tree in REQUIRED_TREES:
                issues.append(f"{tree}/ is missing; the game's runtime code must be packaged")
            continue
        if base.is_symlink():
            issues.append(f"refusing symbolic link {tree}/ in the package")
            continue
        if not base.is_dir():
            issues.append(f"{tree}/ is not a directory")
            continue
        for dirpath, dirnames, filenames in os.walk(base, followlinks=False):
            current = Path(dirpath)
            kept: list[str] = []
            for name in sorted(dirnames):
                child = current / name
                if name in SKIP_DIR_NAMES:
                    continue
                if child.is_symlink():
                    issues.append(f"refusing symbolic link {child.relative_to(root).as_posix()!r} in the package")
                    continue
                kept.append(name)
            dirnames[:] = kept
            for name in sorted(filenames):
                child = current / name
                relative = child.relative_to(root).as_posix()
                if name in SKIP_FILE_NAMES or child.suffix.lower() in SKIP_FILE_SUFFIXES:
                    continue
                if child.is_symlink():
                    issues.append(f"refusing symbolic link {relative!r} in the package")
                    continue
                if not child.is_file():
                    issues.append(f"refusing non-regular file {relative!r} in the package")
                    continue
                add(relative, child)

    for name in NOTICE_FILES:
        notice = root / name
        if notice.is_file() and not notice.is_symlink():
            add(name, notice)

    icon_source = listing.get("icon")
    icon_arcname = ""
    if icon_source is not None:
        icon_arcname = "icon" + icon_source.suffix.lower()
        add(icon_arcname, icon_source)

    # Store listing files referenced by gizlet.toml are copied at their declared
    # repository paths. They are not manifest fields, but shipping them keeps
    # the about pages and art referenced by the project self-contained.
    for role, source in listing.items():
        if role == "icon":
            continue
        add(source.relative_to(root).as_posix(), source)

    return payload, icon_arcname, issues


# ---------------------------------------------------------------------------
# manifest, CHECKSUMS and ZIP


def make_manifest(spec: dict, package: dict, icon_arcname: str) -> dict:
    manifest: dict = {"schema": 3, "kind": "app"}
    for field in COPIED_FIELDS:
        if field in spec:
            manifest[field] = spec[field]
    # runtime is 1 when omitted in gizlet.toml; devices always see it.
    manifest["runtime"] = spec.get("runtime", 1)
    if "platform" in spec:
        manifest["platform"] = spec["platform"]
    manifest["target"] = package["target"]
    manifest["tier"] = package["tier"]
    manifest["entry"] = package["entry"]
    for field in PACKAGE_FIELDS_COPIED:
        if field in package:
            manifest[field] = package[field]
    manifest["icon"] = icon_arcname
    return manifest


def zip_info(name: str, compress_type: int = zipfile.ZIP_DEFLATED) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(name, date_time=FIXED_DATETIME)
    info.create_system = 3  # Unix metadata, even when built on Windows
    info.external_attr = FILE_MODE << 16
    info.compress_type = compress_type
    return info


def build_archive(
    out_path: Path, manifest: dict, payload: dict[str, Path]
) -> tuple[int, str]:
    """Write a deterministic .gzl and return (size, sha256) of the file."""
    manifest_bytes = (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    temporary = out_path.with_name(out_path.name + f".tmp-{os.getpid()}")
    digests: list[tuple[str, str]] = [("manifest.json", hashlib.sha256(manifest_bytes).hexdigest())]
    try:
        with zipfile.ZipFile(
            temporary, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9, allowZip64=False
        ) as archive:
            archive.writestr(zip_info("manifest.json"), manifest_bytes)
            for arcname in sorted(payload):
                source = payload[arcname]
                digest = hashlib.sha256()
                with source.open("rb") as src, archive.open(zip_info(arcname), "w") as dst:
                    while chunk := src.read(CHUNK):
                        digest.update(chunk)
                        dst.write(chunk)
                digests.append((arcname, digest.hexdigest()))
            checksums = "".join(f"{digest}  {name}\n" for name, digest in sorted(digests))
            archive.writestr(zip_info("CHECKSUMS"), checksums.encode("utf-8"))
        size = temporary.stat().st_size
        digest = sha256_file(temporary)
        os.replace(temporary, out_path)
        return size, digest
    finally:
        try:
            temporary.unlink(missing_ok=True)
        except OSError:
            pass


# ---------------------------------------------------------------------------
# command line


def build(root: Path, dist: Path) -> list[tuple[Path, int, str]]:
    spec = load_project(root)
    packages, notes = select_packages(spec)
    for note in notes:
        print(f"note: {note}", file=sys.stderr)

    issues = check_manifest_inputs(spec)
    listing, listing_issues = resolve_listing_files(root, spec)
    issues.extend(listing_issues)
    if issues:
        raise PackagingError("\n".join(f"  - {issue}" for issue in issues))

    built: list[tuple[Path, int, str]] = []
    for package in packages:
        package_issues = check_package_inputs(package)
        if package_issues:
            raise PackagingError("\n".join(f"  - {issue}" for issue in package_issues))
        payload, icon_arcname, payload_issues = collect_payload(root, spec, listing)
        if payload_issues:
            raise PackagingError("\n".join(f"  - {issue}" for issue in payload_issues))
        if not icon_arcname:
            raise PackagingError("the package has no icon to embed; add `icon = \"store/icon.png\"` to gizlet.toml")
        manifest = make_manifest(spec, package, icon_arcname)
        filename = (
            f"{spec['id']}-{spec['version']}-{package['target']}-{package['tier']}.gzl"
        )
        out_path = dist / filename
        size, digest = build_archive(out_path, manifest, payload)
        built.append((out_path, size, digest))
    return built


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--root",
        type=Path,
        default=ROOT,
        help="project directory containing gizlet.toml (default: this repository)",
    )
    parser.add_argument(
        "--dist",
        type=Path,
        default=None,
        help="output directory (default: <root>/dist)",
    )
    args = parser.parse_args(argv)
    root = args.root.resolve()
    dist = args.dist.resolve() if args.dist is not None else root / "dist"
    try:
        built = build(root, dist)
    except PackagingError as error:
        print("error: could not build the .gzl package:", file=sys.stderr)
        print(error, file=sys.stderr)
        return 1
    except OSError as error:
        print(f"error: could not build the .gzl package: {error}", file=sys.stderr)
        return 1
    for path, size, digest in built:
        print(path)
        print(f"size: {size} bytes")
        print(f"sha256: {digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
