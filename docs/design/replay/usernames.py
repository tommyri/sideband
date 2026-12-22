"""Apply the approved username rule to existing join flows, preserving history."""
from io import BytesIO
import json
from pathlib import Path
import zipfile

workspace = Path(__file__).resolve().parents[1] / 'Sideband workspace.figcraft'
old = '3–32 lowercase letters, digits, underscores or dots.'
hint = '3–32 letters, numbers, emoji, underscores or dots.'
out = BytesIO()
with zipfile.ZipFile(workspace) as source, zipfile.ZipFile(out, 'w') as target:
    for entry in source.infolist():
        raw = source.read(entry)
        if entry.filename == 'document.json':
            doc = json.loads(raw)
            nodes = doc['nodes']

            def children(node):
                return (nodes[str(key)] for key in node.get('children', []))

            def revise(node):
                if node.get('characters') == old:
                    node.update(name=hint, characters=hint)
                for child in children(node):
                    revise(child)

            join = next(nodes[str(key)] for key in doc['pages']
                        if nodes[str(key)]['name'] == 'Join a server')
            for section in children(join):
                if not section['name'].startswith('Archive'):
                    revise(section)
            raw = json.dumps(doc, ensure_ascii=False, separators=(',', ':')).encode()
        target.writestr(entry, raw)
with zipfile.ZipFile(out) as check:
    assert check.testzip() is None
if out.getvalue() != workspace.read_bytes():
    workspace.write_bytes(out.getvalue())
