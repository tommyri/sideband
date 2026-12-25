#!/usr/bin/env python3
"""Check that one bot event passes promptly through the sample NGINX site.

Runs ss-server on localhost and NGINX in Docker with nginx-sideband.conf,
changing only the upstream address. Needs openssl, a built ss-server and
Docker Desktop, where containers reach the host's loopback listeners.

    cargo build --locked -p ss-server
    python3 deploy/check-nginx-events.py [path/to/ss-server]
"""
import http.client, json, os, pathlib, re, socket, ssl, subprocess, sys, tempfile, threading, time

HOST = "sideband.example.com"
IMAGE = "nginx:stable-alpine"
WAIT = 20  # Seconds to watch, past one 15-second keep-alive.
LIMIT = 1.0
ROOT = pathlib.Path(__file__).resolve().parent.parent


def free_port(kind=socket.SOCK_STREAM):
    with socket.socket(socket.AF_INET, kind) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def request(port, tls, token, method, path, body=None):
    conn = http.client.HTTPSConnection(HOST, port, context=tls, timeout=WAIT + 10)
    conn.sock = tls.wrap_socket(socket.create_connection(("127.0.0.1", port), WAIT + 10), server_hostname=HOST)
    headers = {"Authorization": "Bot " + token, "Content-Type": "application/json"}
    conn.request(method, path, body and json.dumps(body), headers)
    return conn, conn.getresponse()


def ready(port, tls):
    for _ in range(100):
        try:
            if request(port, tls, "", "GET", "/api/v1/server")[1].status == 200:
                return
        except OSError:
            pass
        time.sleep(0.2)
    raise SystemExit("port %d did not start serving" % port)


def listen(port, tls, token, seen):
    """Record (time, what) for the response headers and every line after them."""
    try:
        response = request(port, tls, token, "GET", "/api/v1/events")[1]
        seen.append((time.monotonic(), "headers %d" % response.status))
        for line in response:
            if line.startswith(b":"):
                seen.append((time.monotonic(), "keep-alive"))
            elif line.startswith(b"data:"):
                seen.append((time.monotonic(), next(iter(json.loads(line[5:])))))
    except (OSError, http.client.HTTPException):
        pass  # Nothing arrived before the timeout, or the check is over.


def main():
    binary = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "target/debug/ss-server").resolve()
    direct, proxied = free_port(), free_port()
    name = "sideband-nginx-events-%d" % os.getpid()
    with tempfile.TemporaryDirectory() as temp:
        temp = pathlib.Path(temp).resolve()
        cert, key = temp / "fullchain.pem", temp / "privkey.pem"
        subprocess.run(
            ["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "1",
             "-subj", "/CN=" + HOST, "-addext", "subjectAltName=DNS:" + HOST, "-keyout", key, "-out", cert],
            check=True, stderr=subprocess.DEVNULL)
        site, count = re.subn(r"server 127\.0\.0\.1:8443\b", "server host.docker.internal:%d" % direct,
                              (ROOT / "deploy/nginx-sideband.conf").read_text())
        assert count == 1, "the upstream address in nginx-sideband.conf changed"
        (temp / "site.conf").write_text(site)
        data = temp / "data"
        env = {**os.environ, "SS_BIND_QUIC": "127.0.0.1:%d" % free_port(socket.SOCK_DGRAM),
               "SS_BIND_HTTP": "127.0.0.1:%d" % direct, "SS_INTERNAL_BIND": "127.0.0.1:%d" % free_port(),
               "SS_PUBLIC_HOST": HOST, "SS_TLS_MODE": "files", "SS_TLS_CERT": str(cert), "SS_TLS_KEY": str(key)}
        tls = ssl.create_default_context(cafile=str(cert))
        with open(temp / "server.log", "w") as log:
            subprocess.run([binary, "init", "--data-dir", data], env=env, check=True, stdout=log, stderr=log)
            server = subprocess.Popen([binary, "run", "--data-dir", data], env=env, stdout=log, stderr=log)
        try:
            ready(direct, tls)
            for bot in ("other", "probe"):
                created = subprocess.run([binary, "bot", "create", "--username", bot, "--data-dir", data],
                                         env=env, check=True, capture_output=True, text=True).stdout
            token = created.split()[-1]
            subprocess.run(
                ["docker", "run", "-d", "--name", name, "-p", "127.0.0.1:%d:443" % proxied,
                 "-v", "%s:/etc/nginx/conf.d/default.conf:ro" % (temp / "site.conf"),
                 "-v", "%s:/etc/letsencrypt/live/%s/fullchain.pem:ro" % (cert, HOST),
                 "-v", "%s:/etc/letsencrypt/live/%s/privkey.pem:ro" % (key, HOST),
                 "-v", "%s:/etc/ssl/certs/ca-certificates.crt:ro" % cert, IMAGE],
                check=True, stdout=subprocess.DEVNULL)
            ready(proxied, tls)
            members = json.load(request(direct, tls, token, "GET", "/api/v1/members")[1])["members"]
            other = next(m["user"]["id"] for m in members if m["user"]["username"] == "other")
            dm = json.load(request(direct, tls, token, "POST", "/api/v1/dms", {"userIds": [other]})[1])
            channel = dm["dmChannel"]["id"].replace("+", "-").replace("/", "_")
            streams = {"direct": [], "through NGINX": []}
            for port, seen in zip((direct, proxied), streams.values()):
                threading.Thread(target=listen, args=(port, tls, token, seen), daemon=True).start()
            time.sleep(2)
            sent = time.monotonic()
            posted = request(direct, tls, token, "POST", "/api/v1/channels/%s/messages" % channel, {"content": "hi"})[1]
            assert posted.status == 200, posted.read()
            time.sleep(WAIT)
        except BaseException:
            print((temp / "server.log").read_text()[-3000:], file=sys.stderr)
            subprocess.run(["docker", "logs", name], check=False)
            raise
        finally:
            subprocess.run(["docker", "rm", "-f", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            server.terminate()
            server.wait(30)
    for label, seen in streams.items():
        print(label + ", seconds after the post:", ", ".join("%s %+.3f" % (what, at - sent) for at, what in seen) or "nothing")
        if not any(what == "messageCreated" and at - sent <= LIMIT for at, what in seen):
            raise SystemExit("the event did not arrive within %g s" % LIMIT)


if __name__ == "__main__":
    main()
