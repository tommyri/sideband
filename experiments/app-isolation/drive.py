# usage: drive.py OUT PHASES TIMEOUT  - runs the test app and records every request that reaches the listener
import http.server,threading,subprocess,sys,os,time,json
out,phases,limit=sys.argv[1],sys.argv[2],float(sys.argv[3]); hits=[]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s): hits.append(s.path); s.send_response(200); s.send_header('Access-Control-Allow-Origin','*'); s.send_header('Content-Type','text/event-stream' if s.path.endswith('es') else 'text/javascript'); s.send_header('Content-Length','1'); s.end_headers(); s.wfile.write(b'\n')
    def log_message(s,*a): pass
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),H); threading.Thread(target=srv.serve_forever,daemon=True).start()
if os.path.exists(out): os.remove(out)
mac=sys.platform=='darwin'
app=os.path.abspath('target/release/bundle/macos/Sideband Isolation Test.app')
exe=app+'/Contents/MacOS/socialspeak-desktop' if mac else os.path.abspath('target/release/socialspeak-desktop'+('.exe' if os.name=='nt' else ''))
if not os.path.exists(exe): sys.exit('missing '+exe)
own={k:v for k,v in os.environ.items() if k.startswith('SPIKE_')}
own.update(SPIKE_OUT=os.path.abspath(out),SPIKE_PORT=str(srv.server_port),SPIKE_PHASES=phases)
p=subprocess.Popen(['open','-g','-n','-W',app,*sum((['--env',k+'='+v] for k,v in own.items()),[])]) if mac else subprocess.Popen([exe],env={**os.environ,**own})
end=time.time()+limit
while p.poll() is None and time.time()<end: time.sleep(.2)
if p.poll() is None:
    print('TIMED OUT, stopping the test app'); subprocess.run(['pkill','-f',exe]) if mac else p.kill()
print('requests that got out:',sorted(set(hits)))

for line in open(out,encoding='utf-8') if os.path.exists(out) else ['NO RESULTS']: print(line.strip()[:1500])
