// Runs JavaScript in one of the windows and prints the answer. For checks only:
// needs `run.mjs --drive`. node drive.mjs 57881 'return document.title'
import { connect } from 'node:net'
export const drive = (port, code) => new Promise((ok, no) => {
  const s = connect(port, '127.0.0.1', () => s.end(code)); s.on('error', no)
  let out = ''; s.on('data', (d) => { out += d }); s.on('close', () => { try { const v = JSON.parse(out); v?.failed ? no(new Error(v.failed)) : ok(v) } catch { no(new Error(out)) } })
})
if (process.argv[1]?.endsWith('drive.mjs')) console.log(JSON.stringify(await drive(Number(process.argv[2]), process.argv[3]), null, 1))
