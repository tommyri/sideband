#!/usr/bin/env python3
"""Check tracked paths for local artifacts. Gitleaks handles secret contents."""

from pathlib import Path
import subprocess
import sys

WORKSPACE = "docs/design/Sideband workspace.figcraft"
# The sound pack that people unpack to make their own.
EXAMPLE_PACK = "examples/sound-packs/radio-operator.zip"
MIB = 1024 * 1024


def violation(name: str, size: int = 0) -> str | None:
    path = Path(name)
    if any(part in {".worktrees", ".codex", ".codebase-memory", "node_modules", "target"}
           for part in path.parts):
        return "local workspace or generated output"
    if path.name.startswith(".env") and not path.name.endswith(".example"):
        return "environment data"
    if path.suffix.lower() in {".pem", ".key", ".p12", ".pfx", ".db", ".sqlite", ".sqlite3"}:
        return "credential or runtime database"
    # The CLI writes `sideband-pins.json`; any `*pins.json` is a pin store.
    if path.name in {"sessions.json", "identity.json"} or path.name.endswith("pins.json"):
        return "local identity or session data"
    suffix = path.suffix.lower()
    # The editable workspace already contains 70.8 MiB of compressed design
    # data. Keep a bounded allowance for that one source, never its exports.
    if suffix == ".figcraft" and name != WORKSPACE:
        return f"additional FigCraft file; use {WORKSPACE}"
    limit = 80 if name == WORKSPACE else 10
    if size > limit * MIB:
        return f"asset exceeds {limit} MiB; review before publishing"
    if name == EXAMPLE_PACK:
        return None
    if suffix == ".wav" and _is_test_fixture(path):
        return None
    if suffix in {".wav", ".zip"}:
        return "local recording or evidence export"
    return None


def _is_test_fixture(path: Path) -> bool:
    """Audio under `<crate>/tests/fixtures/` is checked-in test input."""
    parts = path.parts
    return any(parts[i:i + 2] == ("tests", "fixtures") for i in range(len(parts) - 1))


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    names = subprocess.check_output(["git", "ls-files", "-z"], cwd=root).decode().split("\0")
    failures = []
    for name in filter(None, names):
        path = root / name
        reason = violation(name, path.stat().st_size if path.is_file() else 0)
        if reason:
            failures.append(f"{name}: {reason}")
    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print("Tracked-file publication checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
