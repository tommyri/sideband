#!/usr/bin/env python3
"""Runs hostile apps in the packaged test app while it is in a real voice room.

usage: voice.py OUT_DIR [ROUNDS] [boost=none|high|critical|audio] [busy=N] [mic=plain|cleaned]    from the repository root

Starts a throwaway server, six talking test users and a separate listener, all
on this computer. Playback uses the real speakers at volume zero. The
microphone stays closed. `boost=none` runs without Sideband's protection for
its network threads. `busy=N` also runs N other programs that never rest.
`mic=plain` opens the microphone and sends what it hears to that server.
`mic=cleaned` also removes echo and noise. Only numbers are saved. Both need
the build from `limits.py`.
"""
import json, os, signal, socket, subprocess, sys, time

out, rounds = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 1
os.makedirs(out, exist_ok=True)
root = os.path.abspath('target/release')
app = f'{root}/bundle/macos/Sideband Isolation Test.app'
mac, dot = sys.platform == 'darwin', '.exe' if os.name == 'nt' else ''
exe = f'{app}/Contents/MacOS/socialspeak-desktop' if mac else f'{root}/socialspeak-desktop{dot}'
data, state, pins = f'{out}/server', f'{out}/users.txt', f'{out}/pins.json'
TALKERS, USERS = 6, 9
running = []


def port(kind):
    with socket.socket(socket.AF_INET, kind) as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def start(args, log, **env):
    p = subprocess.Popen(args, stdout=open(f'{out}/{log}', 'w'), stderr=subprocess.STDOUT, env={**os.environ, **env})
    running.append(p)
    return p


def load(quic, users, seconds, log):
    invite = [] if os.path.exists(state) else ['--invite', owner_invite]
    return start([f'{root}/ss-cli{dot}', 'load', f'127.0.0.1:{quic}', '--bots', str(users), '--channels', '1',
                  '--duty', '1', '--burst', '600', '--text-rate', '0', '--duration', str(seconds),
                  '--state', state, '--pin-file', pins, '--accept-pin', *invite], log)


try:
    owner_invite = ''
    if not os.path.exists(data):
        text = subprocess.run([f'{root}/ss-server{dot}', 'init', '--data-dir', data], check=True, capture_output=True, text=True).stdout
        owner_invite = text.split('owner invite:')[1].split()[0]
    quic = port(socket.SOCK_DGRAM)
    start([f'{root}/ss-server{dot}', 'run', '--data-dir', data], 'server.log', SS_BIND_QUIC=f'127.0.0.1:{quic}',
          SS_BIND_HTTP=f'127.0.0.1:{quic}', SS_INTERNAL_BIND=f'127.0.0.1:{port(socket.SOCK_STREAM)}')
    time.sleep(2)
    # Every run has a new port, so the pin is new too.
    if os.path.exists(pins):
        os.remove(pins)
    if load(quic, USERS, 1, 'users.log').wait(timeout=300):
        sys.exit(f'could not make the test users, see {out}/users.log')
    tokens = {f[1]: f[3] for f in (line.split() for line in open(state)) if f and f[0] == 'user'}
    spare = [tokens[name] for name in sorted(tokens, key=lambda n: (len(n), n))[TALKERS:USERS]]
    voice = '|'.join([str(quic), pins, *spare])
    mic = next((a.partition('=')[2] for a in sys.argv[3:] if a.startswith('mic=')), '')
    # Leaves five minutes to answer when the system asks about the microphone.
    limit = 150 * rounds + (300 if mic else 0)
    load(quic, TALKERS, limit + 30, 'talkers.log')
    time.sleep(2)
    start([exe], 'listener.log', SPIKE_VOICE=voice, SPIKE_PEER=f'{out}/heard.jsonl')
    results = f'{out}/results.jsonl'
    if os.path.exists(results):
        os.remove(results)
    own = {k: v for k, v in os.environ.items() if k.startswith('SPIKE_')}
    own |= {'SPIKE_OUT': results, 'SPIKE_VOICE': voice, 'SPIKE_PORT': '1', 'SPIKE_PHASES': ','.join(['voice'] * rounds)}
    if mic:
        own['SPIKE_MIC'] = mic
    for name, _, value in (arg.partition('=') for arg in sys.argv[3:]):
        if name == 'boost':
            own['SPIKE_BOOST'] = value
        if name == 'busy':
            for _ in range(int(value)):
                start([sys.executable, '-c', 'while True: pass'], 'busy.log')
    if mac:
        args = [x for k, v in own.items() for x in ('--env', f'{k}={v}')]
        main = subprocess.Popen(['open', '-g', '-n', '-W', app, *args])
    else:
        main = start([exe], 'app.log', **own)
    try:
        main.wait(timeout=limit)
    except subprocess.TimeoutExpired:
        print('TIMED OUT, stopping the test app')
        subprocess.run(['pkill', '-f', exe]) if mac else main.kill()
finally:
    for p in reversed(running):
        if p.poll() is None:
            p.terminate() if dot else p.send_signal(signal.SIGINT)
            try:
                p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                p.kill()

heard = [json.loads(line) for line in open(f'{out}/heard.jsonl')]


def tracks(snapshot):
    return {s['track']: s['lost'] for s in (snapshot.get('more') or {}).get('speakers', [])}


def lost(before, after, which):
    a, b = tracks(before), tracks(after)
    return sum(n - a.get(t, 0) for t, n in b.items() if which(t))


# The talkers joined first, then the listener and the app, whose tone has the highest track.
print(f'{"":36}{"in Sideband":^60}{"at the listener":^24}')
print(f'{"while running":36}{"silent gaps":>12}{"cuts":>6}{"lost":>6}{"mix max":>9}{"net p99":>9}{"net max":>9}{"over 40":>9}{"app tone lost":>16}{"others lost":>13}')
boosts, sent = set(), []
for line in open(f'{out}/results.jsonl'):
    r = json.loads(line)
    if r['kind'] == 'boost':
        boosts.add(f'{r["mode"]}: {r["result"]}, priority {r["priority"]}')
    if r['kind'] == 'failed':
        print('FAILED', r)
    if r['kind'] != 'voice':
        continue
    a, b = r['before']['play'], r['after']['play']
    cuts = b['more']['playback']['forced'] - a['more']['playback']['forced']
    during = [h['heard'] for h in heard if r['from'] <= h['at'] <= r['to'] + 500]
    own = max(tracks(during[-1]))
    print(f'{r["name"]:36}{b["underruns"] - a["underruns"]:>12}{cuts:>6}{lost(a, b, lambda t: t != own):>6}{r["mix"]["max"]:>9.1f}{r["net"]["p99"]:>9.1f}{r["net"]["max"]:>9.1f}{r["net"]["over40"]:>9}'
          f'{lost(during[0], during[-1], lambda t: t == own):>16}{lost(during[0], during[-1], lambda t: t != own):>13}')
    if a.get('mic'):
        voice = sorted(tracks(during[-1]))[-2]
        m = r['mic']
        sent.append(f'{r["name"]:36}{m["ofMs"] - m["gotMs"]:>12.0f}{m["max"]:>12.1f}{m["over40"]:>9}{b["overruns"] - a["overruns"]:>10}{b["overBudget"] - a["overBudget"]:>10}'
                    f'{b["sent"] - a["sent"]:>8}{lost(during[0], during[-1], lambda t: t == voice):>18}{b["more"]["inputDbfs"]:>10.0f}')
if sent:
    print(f'\n{"from the microphone":36}{"missing ms":>12}{"longest gap":>12}{"over 40":>9}{"overruns":>10}{"too slow":>10}{"sent":>8}{"lost at listener":>18}{"level dB":>10}')
    print('\n'.join(sent), end='\n\n')
print('"Mix" is the same for the thread that mixes sound. "Silent gaps" and "cuts" need speakers.')
print('"Net" is how many ms late Sideband\'s own network threads ran.')
print('"Others lost" is the test itself falling behind. Rows where it is not 0 prove nothing.')
print('Fix:', '; '.join(sorted(boosts)) or 'as Sideband ships')
