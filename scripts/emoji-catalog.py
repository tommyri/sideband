#!/usr/bin/env python3
"""Generate crates/ss-core/data/emoji-catalog.json from the pinned emoji data.

The source is `emoji.json` from iamcal/emoji-data, the data set Slack's emoji
shortcodes come from (#99, decision 1). It is vendored unmodified in
`scripts/emoji-data/` with its MIT licence, and its SHA-256 is checked before
it is read, so the catalog can be regenerated and checked offline.

The vendored copy is release v16.0.0, the newest release of the data set
(Emoji 16.0), at tag commit 2771d0b1b3af25c069086e68e38f901c3dda8bdf. It is
byte-identical to `package/emoji.json` in the npm package
`emoji-datasource@16.0.0`. To fetch it again:

    curl -o scripts/emoji-data/emoji.json https://raw.githubusercontent.com/\\
    iamcal/emoji-data/2771d0b1b3af25c069086e68e38f901c3dda8bdf/emoji.json
    shasum -a 256 scripts/emoji-data/emoji.json   # must equal PIN["sha256"]

To move to a newer release, update `PIN`, replace the two vendored files,
rerun this script and record the change in THIRD_PARTY_NOTICES.md.

What the catalog contains:

- Every emoji in the source except the five lone skin-tone modifiers
  (category `Component`), which Unicode lists as components rather than
  fully-qualified emoji. Entries follow the source's `sort_order`, which is
  Unicode's order.
- `name` is the source's `short_name`, Slack's primary shortcode; `aliases`
  are its other `short_names`, then the `LEGACY_ALIASES` that keep names the
  desktop app accepted before #99 working.
- `emoji` and `skins` are the source's `unified` sequences, which are fully
  qualified. `skins` lists each skin-tone variant in light-to-dark order: 5
  for one person, or 25 for two (first person's tone, then the second's).
- `keywords` are the words of the source's Unicode name and subcategory that
  are not already a shortcode of the entry. The source has no other keywords.
- `spoken` is what a screen reader says for the emoji (#79): the source's
  Unicode character name in lower case, without a closing “sign” or
  “symbol” when two or more words remain (“thumbs up”, “hundred points”,
  but “atom symbol”). The source has Unicode's formal names, not CLDR's
  short names, so some differ from what phones say (“heavy black heart”
  for ❤️, CLDR's “red heart”).

Run: python3 scripts/emoji-catalog.py [--check] [--root DIR] [--input FILE]
Tests: python3 scripts/emoji-catalog.test.py
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent.parent
INPUT = Path("scripts/emoji-data/emoji.json")
OUTPUT = Path("crates/ss-core/data/emoji-catalog.json")

PIN = {
    "dataset": "iamcal/emoji-data",
    "version": "16.0.0",
    "commit": "2771d0b1b3af25c069086e68e38f901c3dda8bdf",
    "url": "https://raw.githubusercontent.com/iamcal/emoji-data/"
    "2771d0b1b3af25c069086e68e38f901c3dda8bdf/emoji.json",
    "sha256": "1d602e65be88772bf8cc368ce16b855d719eeddbafe128d471b80203f494d29f",
    "licence": "MIT",
}

# Names the desktop app knew before #99 that are not Slack's, mapped to the
# Slack name of the same emoji. They stay as aliases so old messages render.
LEGACY_ALIASES = {
    "thinking": "thinking_face",
    "party": "partying_face",
    "check": "white_check_mark",
    "gaming": "video_game",
}

# Unicode lists the lone skin-tone modifiers as components, not emoji.
SKIPPED_CATEGORIES = {"Component"}
SKIN_TONES = ("1F3FB", "1F3FC", "1F3FD", "1F3FE", "1F3FF")
STOPWORDS = {"and", "of", "the", "with"}
# Closing words Unicode's formal names add and CLDR's short names leave out.
SPOKEN_SUFFIXES = (" sign", " symbol")
# The characters the desktop renderer matches between colons.
SHORTCODE = re.compile(r"^[a-z0-9_+-]+$")


class CatalogError(ValueError):
    pass


def sequence(unified: str) -> str:
    """`1F44D-1F3FB` as a string of those code points."""
    return "".join(chr(int(part, 16)) for part in unified.split("-"))


def read_source(path: Path) -> list[dict]:
    data = path.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != PIN["sha256"]:
        raise CatalogError(
            f"{path}: SHA-256 {digest} does not match the pinned "
            f"{PIN['dataset']} v{PIN['version']} ({PIN['sha256']})"
        )
    return json.loads(data)


def keywords(record: dict, names: list[str]) -> list[str]:
    words = re.split(r"[^a-z0-9]+", f"{record['name']} {record['subcategory']}".lower())
    seen = set(names) | STOPWORDS | {""}
    out = []
    for word in words:
        if word not in seen:
            seen.add(word)
            out.append(word)
    return out


def spoken(record: dict) -> str:
    """`THUMBS UP SIGN` as “thumbs up”; `ATOM SYMBOL` keeps its “symbol”."""
    words = " ".join(record["name"].split()).lower()
    if not words:
        raise CatalogError(f"{record['short_name']}: no Unicode name")
    for suffix in SPOKEN_SUFFIXES:
        rest = words.removesuffix(suffix)
        if rest != words and len(rest.split()) >= 2:
            return rest
    return words


def skins(record: dict) -> list[str]:
    variations = record.get("skin_variations") or {}
    for key in variations:
        if not all(part in SKIN_TONES for part in key.split("-")):
            raise CatalogError(f"{record['short_name']}: unknown skin variation {key}")
    if len(variations) not in (0, 5, 25):
        raise CatalogError(f"{record['short_name']}: {len(variations)} skin variations")
    # Tones sort light to dark; two-person variants sort by the first person's
    # tone, then the second's. Some two-person emoji key the same tone for
    # both as one tone (`1F3FB`), others as a pair (`1F3FB-1F3FB`).
    def order(key: str) -> tuple[int, ...]:
        tones = tuple(SKIN_TONES.index(part) for part in key.split("-"))
        return tones * 2 if len(variations) == 25 and len(tones) == 1 else tones

    keys = sorted(variations, key=order)
    if len({order(key) for key in keys}) != len(keys):
        raise CatalogError(f"{record['short_name']}: two skin variations share a tone")
    return [sequence(variations[key]["unified"]) for key in keys]


def build(records: list[dict]) -> dict:
    records = sorted(
        (r for r in records if r["category"] not in SKIPPED_CATEGORIES),
        key=lambda r: r["sort_order"],
    )
    legacy_for = {}
    for alias, target in LEGACY_ALIASES.items():
        legacy_for.setdefault(target, []).append(alias)
    categories: list[str] = []
    entries = []
    taken: dict[str, str] = {}
    emoji_seen: set[str] = set()
    newest = (0, 0)
    for record in records:
        name = record["short_name"]
        aliases = [n for n in record["short_names"] if n != name]
        aliases += legacy_for.pop(name, [])
        for shortcode in [name, *aliases]:
            if not SHORTCODE.match(shortcode):
                raise CatalogError(f"{shortcode!r} uses a character outside a-z 0-9 _ + -")
            if shortcode in taken:
                raise CatalogError(f"{shortcode!r} names both {taken[shortcode]} and {name}")
            taken[shortcode] = name
        emoji = sequence(record["unified"])
        variants = skins(record)
        for value in [emoji, *variants]:
            if value in emoji_seen:
                raise CatalogError(f"{name}: sequence {value!r} is listed twice")
            emoji_seen.add(value)
        if record["category"] not in categories:
            categories.append(record["category"])
        major, minor = (int(part) for part in record["added_in"].split("."))
        newest = max(newest, (major, minor))
        entry = {
            "name": name,
            "emoji": emoji,
            "aliases": aliases,
            "keywords": keywords(record, [name, *aliases]),
            "spoken": spoken(record),
            "category": record["category"],
            "version": record["added_in"],
        }
        if variants:
            entry["skins"] = variants
        entries.append(entry)
    if legacy_for:
        raise CatalogError(f"legacy aliases point at missing names: {sorted(legacy_for)}")
    emoji_version = f"{newest[0]}.{newest[1]}"
    return {
        "source": (
            f"Generated by scripts/emoji-catalog.py from {PIN['dataset']} v{PIN['version']} "
            f"(emoji.json, SHA-256 {PIN['sha256']}), the data set Slack's shortcodes come from; "
            f"{PIN['licence']} licence, see THIRD_PARTY_NOTICES.md. Do not edit by hand. "
            "ss-server refuses every name and alias here for custom emoji; the desktop app "
            "renders them and offers them in the `:` suggestions."
        ),
        "dataset": PIN["dataset"],
        "version": PIN["version"],
        "emojiVersion": emoji_version,
        "licence": PIN["licence"],
        "sha256": PIN["sha256"],
        "categories": categories,
        "emoji": entries,
    }


def render(catalog: dict) -> str:
    """Stable text: header fields one per line, one emoji entry per line."""
    compact = {"ensure_ascii": False, "separators": (",", ":")}
    lines = ["{"]
    for key, value in catalog.items():
        if key == "emoji":
            continue
        lines.append(f"  {json.dumps(key)}: {json.dumps(value, ensure_ascii=False)},")
    lines.append('  "emoji": [')
    body = [f"    {json.dumps(entry, **compact)}" for entry in catalog["emoji"]]
    lines.append(",\n".join(body))
    lines.append("  ]")
    lines.append("}")
    return "\n".join(lines) + "\n"


def generate(source: Path) -> str:
    return render(build(read_source(source)))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if the catalog is stale")
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--input", type=Path, help=f"source file (default {INPUT})")
    args = parser.parse_args(argv)
    source = args.input or args.root / INPUT
    try:
        text = generate(source)
    except (CatalogError, OSError, json.JSONDecodeError) as error:
        print(f"emoji-catalog: {error}", file=sys.stderr)
        return 1
    output = args.root / OUTPUT
    if args.check:
        current = output.read_text(encoding="utf-8") if output.exists() else ""
        if current != text:
            print(
                f"emoji-catalog: {OUTPUT} is stale; run python3 scripts/emoji-catalog.py",
                file=sys.stderr,
            )
            return 1
        return 0
    output.write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
