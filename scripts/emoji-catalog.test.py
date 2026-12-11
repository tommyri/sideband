#!/usr/bin/env python3
"""Tests for emoji-catalog.py. Run: python3 scripts/emoji-catalog.test.py"""

import importlib.util
import io
import json
from contextlib import redirect_stderr
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

_spec = importlib.util.spec_from_file_location(
    "emoji_catalog", Path(__file__).resolve().parent / "emoji-catalog.py"
)
gen = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = gen
_spec.loader.exec_module(gen)

SOURCE = gen.ROOT / gen.INPUT

# The 31 shortcodes the desktop app had before #99, with their emoji.
LEGACY = {
    "smile": "😄", "grin": "😁", "joy": "😂", "slightly_smiling_face": "🙂", "wink": "😉",
    "heart": "❤️", "heart_eyes": "😍", "thinking": "🤔", "eyes": "👀", "cry": "😢",
    "sob": "😭", "angry": "😠", "scream": "😱", "sunglasses": "😎", "tada": "🎉",
    "party": "🥳", "thumbsup": "👍", "thumbsdown": "👎", "wave": "👋", "clap": "👏",
    "pray": "🙏", "fire": "🔥", "rocket": "🚀", "check": "✅", "x": "❌", "warning": "⚠️",
    "gaming": "🎮", "headphones": "🎧", "coffee": "☕", "+1": "👍", "-1": "👎",
}
ENTRY_KEYS = {
    "name", "emoji", "aliases", "keywords", "spoken", "category", "version", "skins",
}


class Generated(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.records = gen.read_source(SOURCE)
        cls.text = gen.generate(SOURCE)
        cls.catalog = json.loads(cls.text)

    def test_output_is_deterministic_and_checked_in(self):
        self.assertEqual(gen.generate(SOURCE), self.text)
        with redirect_stderr(io.StringIO()):
            self.assertEqual(gen.main(["--check"]), 0)
        self.assertEqual((gen.ROOT / gen.OUTPUT).read_text(encoding="utf-8"), self.text)

    def test_header_records_the_pin(self):
        catalog = self.catalog
        self.assertIsInstance(catalog["source"], str)
        self.assertIn("iamcal/emoji-data v16.0.0", catalog["source"])
        self.assertEqual(
            (catalog["dataset"], catalog["version"], catalog["licence"], catalog["sha256"]),
            ("iamcal/emoji-data", "16.0.0", "MIT", gen.PIN["sha256"]),
        )
        self.assertEqual(catalog["emojiVersion"], "16.0")
        self.assertEqual(
            catalog["categories"],
            [
                "Smileys & Emotion", "People & Body", "Animals & Nature", "Food & Drink",
                "Travel & Places", "Activities", "Objects", "Symbols", "Flags",
            ],
        )

    def test_entries_follow_the_schema(self):
        entries = self.catalog["emoji"]
        self.assertEqual(len(entries), 1906)
        for entry in entries:
            self.assertLessEqual(set(entry), ENTRY_KEYS, entry["name"])
            self.assertIsInstance(entry["name"], str)
            self.assertIsInstance(entry["emoji"], str)
            self.assertTrue(all(isinstance(a, str) for a in entry["aliases"]))
            self.assertTrue(all(isinstance(k, str) and k for k in entry["keywords"]))
            self.assertRegex(entry["spoken"], r"^\S(.*\S)?$", entry["name"])
            self.assertEqual(entry["spoken"], entry["spoken"].lower(), entry["name"])
            self.assertIn(entry["category"], self.catalog["categories"])
            self.assertRegex(entry["version"], r"^\d+\.\d+$")
            if "skins" in entry:
                self.assertIn(len(entry["skins"]), (5, 25), entry["name"])
        self.assertEqual(sum(len(e["aliases"]) for e in entries), 65)
        self.assertEqual(sum(len(e.get("skins", [])) for e in entries), 1875)

    def test_every_sequence_is_the_sources_fully_qualified_form(self):
        by_name = {r["short_name"]: r for r in self.records}
        sequences = set()
        for entry in self.catalog["emoji"]:
            record = by_name[entry["name"]]
            self.assertNotEqual(record["category"], "Component")
            self.assertEqual(entry["emoji"], gen.sequence(record["unified"]))
            variations = record.get("skin_variations") or {}
            expected = {gen.sequence(v["unified"]) for v in variations.values()}
            self.assertEqual(set(entry.get("skins", [])), expected)
            forms = [(record["unified"], record["non_qualified"])] + [
                (v["unified"], v["non_qualified"]) for v in variations.values()
            ]
            for unified, loose in forms:
                if loose:
                    self.assertNotEqual(gen.sequence(unified), gen.sequence(loose))
            for value in [entry["emoji"], *entry.get("skins", [])]:
                self.assertNotIn(value, sequences)
                sequences.add(value)
        # Unicode 16.0's emoji-test.txt lists 3,781 fully-qualified emoji.
        self.assertEqual(len(sequences), 3781)

    def test_skins_run_light_to_dark(self):
        thumbs = next(e for e in self.catalog["emoji"] if e["name"] == "+1")
        self.assertEqual(thumbs["skins"], [f"👍{chr(tone)}" for tone in range(0x1F3FB, 0x1F400)])
        handshake = next(e for e in self.catalog["emoji"] if e["name"] == "handshake")
        self.assertEqual(handshake["skins"][0], "🤝🏻")
        self.assertEqual(handshake["skins"][1], "🫱🏻‍🫲🏼")
        self.assertEqual(handshake["skins"][24], "🤝🏿")
        one = [(tone,) for tone in range(5)]
        two = [(first, second) for first in range(5) for second in range(5)]
        for entry in self.catalog["emoji"]:
            skins = entry.get("skins", [])
            tones = []
            for value in skins:
                found = tuple(ord(c) - 0x1F3FB for c in value if 0x1F3FB <= ord(c) <= 0x1F3FF)
                tones.append(found * 2 if len(skins) == 25 and len(found) == 1 else found)
            self.assertEqual(tones, {0: [], 5: one, 25: two}[len(skins)], entry["name"])

    def test_spoken_names_are_unicode_names_without_a_closing_sign(self):
        spoken = {e["name"]: e["spoken"] for e in self.catalog["emoji"]}
        self.assertEqual(spoken["+1"], "thumbs up")
        self.assertEqual(spoken["tada"], "party popper")
        self.assertEqual(spoken["100"], "hundred points")
        self.assertEqual(spoken["fire"], "fire")
        # One word left would say too little.
        self.assertEqual(spoken["atom_symbol"], "atom symbol")
        self.assertEqual(gen.spoken({"name": "WARNING SIGN", "short_name": "warning"}), "warning sign")
        self.assertEqual(gen.spoken({"name": "Norway Flag", "short_name": "flag-no"}), "norway flag")

    def test_names_are_unique_and_renderable(self):
        seen = set()
        for entry in self.catalog["emoji"]:
            for name in [entry["name"], *entry["aliases"]]:
                self.assertRegex(name, gen.SHORTCODE)
                self.assertNotIn(name, seen)
                seen.add(name)
        self.assertEqual(len(seen), 1906 + 65)

    def test_names_from_before_99_keep_their_emoji(self):
        lookup = {}
        for entry in self.catalog["emoji"]:
            for name in [entry["name"], *entry["aliases"]]:
                lookup[name] = entry["emoji"]
        for name, emoji in LEGACY.items():
            self.assertEqual(lookup.get(name), emoji, name)


class Refusals(unittest.TestCase):
    def test_a_changed_source_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp) / "emoji.json"
            shutil.copyfile(SOURCE, copy)
            with copy.open("ab") as file:
                file.write(b" ")
            with self.assertRaisesRegex(gen.CatalogError, "does not match the pinned"):
                gen.read_source(copy)

    def test_a_stale_catalog_fails_the_check(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / gen.INPUT).parent.mkdir(parents=True)
            shutil.copyfile(SOURCE, root / gen.INPUT)
            (root / gen.OUTPUT).parent.mkdir(parents=True)
            (root / gen.OUTPUT).write_text("{}\n", encoding="utf-8")
            with redirect_stderr(io.StringIO()) as err:
                self.assertEqual(gen.main(["--check", "--root", str(root)]), 1)
            self.assertIn("stale", err.getvalue())
            self.assertEqual(gen.main(["--root", str(root)]), 0)
            self.assertEqual(gen.main(["--check", "--root", str(root)]), 0)

    def record(self, name, unified="1F600", **extra):
        return {
            "short_name": name, "short_names": [name], "unified": unified,
            "non_qualified": None, "name": "TEST", "subcategory": "test",
            "category": "Smileys & Emotion", "sort_order": len(name), "added_in": "1.0",
            **extra,
        }

    def test_duplicate_and_unrenderable_names_are_refused(self):
        legacy = [self.record(target, f"1F6{i:02X}") for i, target in
                  enumerate(gen.LEGACY_ALIASES.values())]
        with self.assertRaisesRegex(gen.CatalogError, "names both"):
            gen.build(legacy + [self.record("thinking", "1F9FF")])
        with self.assertRaisesRegex(gen.CatalogError, "outside"):
            gen.build(legacy + [self.record("Bad", "1F9FF")])
        with self.assertRaisesRegex(gen.CatalogError, "missing names"):
            gen.build(legacy[1:])

    def test_unknown_skin_variations_are_refused(self):
        odd = self.record("odd", skin_variations={"1F3FB-200D": {"unified": "1F600"}})
        with self.assertRaisesRegex(gen.CatalogError, "unknown skin variation"):
            gen.skins(odd)

    def test_keywords_skip_shortcodes_stopwords_and_repeats(self):
        record = {"name": "FACE WITH TEARS OF JOY", "subcategory": "face-smiling"}
        self.assertEqual(gen.keywords(record, ["joy"]), ["face", "tears", "smiling"])


if __name__ == "__main__":
    unittest.main()
