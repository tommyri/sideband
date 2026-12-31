"""Makes the example sound pack from plain tones.

It writes the same file under two names: radio-operator.sideband-sounds to
install, and radio-operator.zip to open and change.

Run `python3 make.py`. For a pack of your own, change ABOUT and SOUNDS.
Each sound is a list of (pitch in Hz, length in ms). Pitch 0 is a pause.
"""
import json
import math
import struct
import zipfile
from pathlib import Path

ABOUT = {"name": "Radio Operator", "author": "Sideband"}
SOUNDS = {
    "direct-message": [(1320, 70), (0, 40), (1320, 70), (0, 40), (1760, 120)],
    "mention": [(1760, 60), (0, 30), (1760, 60)],
    "channel-message": [(990, 50)],
    "join": [(660, 90), (990, 140)],
    "leave": [(990, 90), (660, 140)],
    "mute": [(440, 70)],
    "unmute": [(880, 70)],
    "deafen": [(440, 70), (0, 30), (330, 110)],
    "moved": [(660, 80), (880, 80), (660, 80), (880, 120)],
    "lost": [(520, 180), (0, 60), (390, 180), (0, 60), (260, 300)],
    "restored": [(520, 90), (780, 90), (1040, 180)],
    "kicked": [(700, 150), (500, 150), (350, 300)],
    "banned": [(300, 250), (0, 80), (300, 250), (0, 80), (200, 600)],
}
RATE = 48_000


def wav(tones):
    """Mono, 16 bits."""
    samples = []
    for pitch, millis in tones:
        count = RATE * millis // 1000
        for i in range(count):
            # Fade in and out, so that a tone doesn't click.
            edge = min(1, i / 240, (count - i) / 480)
            tone = math.sin(math.tau * pitch * i / RATE) * 1.6
            samples.append(round(max(-1, min(1, tone)) * edge * 24_000))
    data = struct.pack(f"<{len(samples)}h", *samples)
    form = struct.pack("<IHHIIHH", 16, 1, 1, RATE, RATE * 2, 2, 16)
    return b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVEfmt " + form + b"data" + struct.pack("<I", len(data)) + data


install = Path(__file__).with_name("radio-operator.sideband-sounds")
with zipfile.ZipFile(install, "w", zipfile.ZIP_DEFLATED) as pack:
    files = {"pack.json": json.dumps(ABOUT, indent=2).encode()}
    files |= {f"{name}.wav": wav(tones) for name, tones in SOUNDS.items()}
    for name, content in files.items():
        # A fixed date, so that the same sounds make the same file.
        entry = zipfile.ZipInfo(name, (2027, 1, 1, 0, 0, 0))
        entry.compress_type = zipfile.ZIP_DEFLATED
        pack.writestr(entry, content)
install.with_suffix(".zip").write_bytes(install.read_bytes())
print(f"Wrote {install.name} and its .zip with {len(SOUNDS)} sounds")
