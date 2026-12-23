# usage: drive.py BINARY PHASES SECONDS WAY:SWITCHES...    for example  inside:off apart:off
# Runs the test app once for each way, all at the same time, and records everything that reaches this computer.
# WAY is open, direct, apart or inside. SWITCHES off closes WebRTC, early connections, early lookups and the microphone.
import json, os, socket, struct, subprocess, sys, tempfile, threading, time
exe, phases, limit, runs = sys.argv[1], sys.argv[2], float(sys.argv[3]), sys.argv[4:]
heard = []
def lookups():  # a looked-up ".local" name is asked for aloud on the network, so it can be heard here
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1); s.bind(('', 5353))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, struct.pack('4sl', socket.inet_aton('224.0.0.251'), socket.INADDR_ANY))
    while True:
        d = s.recvfrom(9000)[0]; i = d.find(b'leak-')
        while i > 0: heard.append(d[i:i + d[i - 1]].decode('latin1')); i = d.find(b'leak-', i + 1)
class Run:
    def __init__(s, spec, n):
        s.way, s.switches = spec.split(':'); s.tag = f'x{os.getpid()}x{n}'; s.tcp, s.udp = [], []; s.out = tempfile.mktemp(suffix='.jsonl'); s.spec = spec
        s.web = socket.create_server(('127.0.0.1', 0)); s.stun = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.stun.bind(('127.0.0.1', 0))
        threading.Thread(target=s.serve, daemon=True).start(); threading.Thread(target=s.listen, daemon=True).start()
    def listen(s):
        while True: s.udp.append(s.stun.recvfrom(2048)[0][:2].hex())
    def serve(s):
        while True: threading.Thread(target=s.one, args=(s.web.accept()[0],), daemon=True).start()
    def one(s, c):
        c.settimeout(2)
        try: d = c.recv(2048)
        except OSError: d = b''
        s.tcp.append(d.split(b' HTTP')[0].decode('latin1').replace(s.tag, '') if d[:4] in (b'GET ', b'POST') else 'webrtc relay' if d[:2] == b'\0\3' else 'encrypted hello' if d[:1] == b'\x16' else 'a silent connection')
        try: c.sendall(b'HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: text/javascript\r\nContent-Length: 1\r\nConnection: close\r\n\r\n\n')
        except OSError: pass
        c.close()
    def start(s):
        try: socket.gethostbyname(f'leak-control{s.tag}.local')
        except OSError: pass
        s.p = subprocess.Popen([exe], stderr=subprocess.DEVNULL, env={**os.environ, 'OUT': s.out, 'PORT': str(s.web.getsockname()[1]), 'UDP': str(s.stun.getsockname()[1]), 'PHASES': phases, 'PEER': s.switches, 'TAG': s.tag, 'WAYS': s.way})
    def end(s):
        try: s.p.wait(max(1, stop - time.time()))
        except subprocess.TimeoutExpired: s.p.kill(); print('TIMED OUT, stopped it')
        time.sleep(.3); print(f'\n=== {s.spec}')
        for l in open(s.out) if os.path.exists(s.out) else []: '"nav"' in l or '"process"' in l or print(l.strip().replace(s.tag, ''))
        os.path.exists(s.out) and os.remove(s.out)
        names = sorted({h.replace(s.tag, '').replace('leak-', '') for h in heard if s.tag + '-' in h or h.endswith(s.tag)})
        print('REACHED tcp:', sorted(set(s.tcp))); print('REACHED webrtc:', len(s.udp)); print('NAMES:', names)
threading.Thread(target=lookups, daemon=True).start(); time.sleep(.3)
all = [Run(r, i) for i, r in enumerate(runs)]; [r.start() for r in all]; stop = time.time() + limit; [r.end() for r in all]
