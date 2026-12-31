"""Original Wood cues for Sideband. Run with --write to regenerate the approved PCM."""
import argparse
from math import cos, exp, pi, sin, tau
from pathlib import Path
from struct import pack

DEST = Path(__file__).resolve().parents[3] / "crates/ss-client-core/src/voice/wood"
# Each partial has a frequency ratio, amplitude and decay multiplier.
MODES = [(1, 1, 1), (2.005, .36, 1.6), (3.906, .21, 2.3), (5.62, .084, 4.2)]
# Duration in ms, calibrated output gain, then a sequence of strikes.
# Each strike specifies MIDI note, start in ms, relative level and pitch bend.
WOOD = {
    "direct-message": (160, 0.089420007827, [(74, 0, 0.76, -0.055), (78, 56, 1, 0.02)]),
    "mention": (170, 0.081952225855, [(81, 0, 1, 0.016), (88, 28, 0.42, -0.03), (85, 59, 0.68, -0.03)]),
    "channel-message": (90, 0.091740036179, [(66, 0, 1, 0.075), (73, 7, 0.18, -0.08)]),
    "join": (140, 0.092115980360, [(64, 0, 0.78, -0.035), (71, 43, 1, -0.055)]),
    "leave": (140, 0.089460088959, [(71, 0, 0.84, 0.03), (64, 44, 1, 0.07)]),
    "mute": (90, 0.115379494067, [(60, 0, 1, 0.2), (48, 12, 0.38, 0.08)]),
    "unmute": (90, 0.117442600650, [(67, 0, 1, -0.22), (79, 8, 0.26, -0.1)]),
    "deafen": (130, 0.091854281628, [(55, 0, 0.9, 0.12), (50, 43, 1, 0.12)]),
    "lost": (170, 0.082218253161, [(69, 0, 0.96, 0.025), (65, 56, 0.86, 0.08), (57, 87, 0.6, 0.2)]),
    "moved": (160, 0.087745313895, [(64, 0, 0.7, -0.04), (69, 38, 0.8, -0.04), (64, 78, 1, 0.03)]),
    "kicked": (180, 0.098336778926, [(62, 0, 0.95, 0.05), (55, 50, 0.95, 0.12), (50, 95, 0.8, 0.18)]),
    "banned": (180, 0.100207951070, [(57, 0, 1, 0.12), (51, 42, 0.95, 0.15), (45, 88, 1, 0.2)]),
    "restored": (180, 0.073837722541, [(62, 0, 0.82, -0.05), (69, 49, 0.88, -0.04), (74, 87, 1, -0.04)]),
}


def synthesize(length, gain, strikes):
    samples = [0.0] * (48 * length)
    for note, start, level, bend in strikes:
        hz = 440 * 2 ** ((note - 69) / 12)
        release = min(42, (length - start) * .4)
        for i in range(start * 48, len(samples)):
            t = i / 48 - start
            phase = tau * hz * .001 * (t + bend * 7 * (1 - exp(-t / 7)))
            attack = .5 - .5 * cos(pi * min(1, t / 2.8))
            tail = .5 - .5 * cos(pi * min(1, (length - (i + 1) / 48) / release))
            tone = sum(a * exp(-t * d / 28) * sin(phase * f) for f, a, d in MODES)
            samples[i] += level * attack * tail * tone
    return pack(f"<{len(samples)}h", *(round(s * gain * 32767) for s in samples))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    for name, score in WOOD.items():
        path = DEST / (name + ".pcm")
        data = synthesize(*score)
        if args.write:
            path.write_bytes(data)
        elif path.read_bytes() != data:
            raise SystemExit(f"Unexpected audio in {path}")
    print(f"{len(WOOD)} Wood cues verified")
