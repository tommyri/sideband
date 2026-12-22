"""Generate the shared username emoji list from Unicode's emoji-test.txt.

Run with the input file path. Source and license are in THIRD_PARTY_NOTICES.md.
"""
from hashlib import sha256
from pathlib import Path
import sys

source = Path(sys.argv[1]).read_bytes()
if sha256(source).hexdigest() != '8f3735cda1f92a779d78af67cf86066bb1f07143dc22f2ac29394d9bc57ab21a':
    sys.exit('Expected Unicode Emoji 18.0 emoji-test.txt')

sequences = []
for line in source.decode().splitlines():
    record = line.partition('#')[0].strip()
    if record:
        codes, status = record.split(';')
        if status.strip() != 'component':
            sequences.append(''.join(chr(int(code, 16)) for code in codes.split()))

target = Path(__file__).resolve().parents[1] / 'crates/ss-core/data/username-emoji.txt'
target.write_text(''.join(sequence + '\n' for sequence in sequences), encoding='utf-8')
