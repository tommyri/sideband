# usage: drive.py OUT PHASES TIMEOUT  - runs the test app and records every request that reaches the listener
import http.server,threading,subprocess,sys,os,time,json
out,phases,limit=sys.argv[1],sys.argv[2],float(sys.argv[3]); hits=[]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s): hits.append(s.path); s.send_response(200); s.send_header('Access-Control-Allow-Origin','*'); s.send_header('Content-Type','text/event-stream' if s.path.endswith('es') else 'text/javascript'); s.send_header('Content-Length','1'); s.end_headers(); s.wfile.write(b'\n')
    def log_message(s,*a): pass
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),H); threading.Thread(target=srv.serve_forever,daemon=True).start()
if os.path.exists(out): os.remove(out)
app=os.path.abspath('target/release/bundle/macos/Sideband Isolation Test.app')
exe=app+'/Contents/MacOS/socialspeak-desktop'
if not os.path.exists(exe): sys.exit('missing '+exe)
p=subprocess.Popen(['open','-g','-n','-W',app,'--env','SPIKE_OUT='+os.path.abspath(out),'--env','SPIKE_PORT=%d'%srv.server_port,'--env','SPIKE_PHASES='+phases])
end=time.time()+limit
while p.poll() is None and time.time()<end: time.sleep(.2)
if p.poll() is None:
    print('TIMED OUT, stopping the test app'); subprocess.run(['pkill','-f',exe])
print('requests that got out:',sorted(set(hits)))
