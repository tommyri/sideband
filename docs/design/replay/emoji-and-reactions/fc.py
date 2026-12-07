import json, subprocess, sys, os
class FC:
    def __init__(self, root):
        roots = root if isinstance(root, list) else [root]
        args = ["figcraft-cli","mcp"]
        for r in roots: args += ["--automation-write-root", r]
        self.p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1)
        self.i = 0
        self.req("initialize", {"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"script","version":"1"}})
        self.note("notifications/initialized", {})
    def note(self, m, p):
        self.p.stdin.write(json.dumps({"jsonrpc":"2.0","method":m,"params":p})+"\n"); self.p.stdin.flush()
    def req(self, m, p):
        self.i += 1
        self.p.stdin.write(json.dumps({"jsonrpc":"2.0","id":self.i,"method":m,"params":p})+"\n"); self.p.stdin.flush()
        while True:
            line = self.p.stdout.readline()
            if not line: raise RuntimeError("closed")
            d = json.loads(line)
            if d.get("id") == self.i:
                if "error" in d: raise RuntimeError(json.dumps(d["error"]))
                return d["result"]
    def tool(self, name, args):
        r = self.req("tools/call", {"name":name, "arguments":args})
        txt = "".join(c.get("text","") for c in r.get("content",[]) if c.get("type")=="text")
        if r.get("isError"): raise RuntimeError(name+": "+txt[:2000])
        try: return json.loads(txt)
        except Exception: return txt
