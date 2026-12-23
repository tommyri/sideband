// Draws the guide apps with Sideband's own renderer, to look at them:
//   node check/pictures.mjs   then open .local/pictures/index.html through a web server
import { createRequire } from 'node:module'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { open } from './room.mjs'
const here = dirname(fileURLToPath(import.meta.url)), kit = join(here, '../..'), desktop = join(kit, '../../apps/desktop'), out = join(kit, '.local/pictures')
const esbuild = createRequire(join(kit, 'x.js'))('esbuild'), shots = []
async function shoot(step, title, play, who = 'you', view = 'room') { const r = await open(join(here, '../guides', `${step}.tsx`)); await play(r); shots.push({ name: `${step.replace('/', '-')}-${title}`, who, view, tree: r[who].draw(view), members: r.you.look().members }); r.close() }
const none = async () => {}, fire = async (r) => { await r.mina.press('Making tea'); await r.owen.press('Up for a game'); await r.you.press('Just here') }
await shoot('campfire/1', 'fire', none); await shoot('campfire/2', 'two', async (r) => { await r.mina.press('Sit down'); await r.owen.press('Sit down') }); await shoot('campfire/4', 'three', fire); await shoot('campfire/4', 'line', fire, 'you', 'line')
const vote = async (r) => { for (const [p, d] of [['mina', 'Tacos'], ['owen', 'Fish soup'], ['jules', 'Pizza']]) await r[p].fill({ name: d }); await r.you.set('Votes open at', Date.parse('2026-12-23T18:00:00')); await r.mina.press('Tacos'); await r.owen.press('Fish soup'); await r.you.press('Tacos') }
await shoot('friday-dinner/1', 'dishes', async (r) => { await r.mina.fill({ name: 'Tacos' }); await r.owen.fill({ name: 'Fish soup' }) })
await shoot('friday-dinner/3', 'secret', vote); await shoot('friday-dinner/5', 'card', async (r) => { await vote(r); await r.later(8 * 60) }, 'you', 'card')
const four = async (r) => { await r.mina.press('Play red'); await r.owen.press('Play yellow'); for (const [p, c] of [['mina', 4], ['owen', 3], ['mina', 3], ['owen', 5], ['mina', 4], ['owen', 4], ['mina', 2]]) await r[p].press(`Column ${c}`) }
await shoot('four-in-a-row/4', 'playing', four, 'owen'); await shoot('four-in-a-row/4', 'won', async (r) => { await r.mina.press('Play red'); await r.owen.press('Play yellow'); for (let i = 0; i < 3; i++) { await r.mina.press('Column 3'); await r.owen.press('Column 5') } await r.mina.press('Column 3') }, 'mina')
const wolf = async (r) => { for (const p of ['mina', 'owen', 'jules']) await r[p].press('Join'); await r.mina.press('Deal') }
await shoot('lone-wolf/1', 'hand', wolf, 'mina'); await shoot('lone-wolf/3', 'done', async (r) => { await wolf(r); for (const p of ['mina', 'owen', 'jules']) await r[p].press(`Play ${r[p].data().deck.mine[0].number}`) }, 'mina')
const entry = `import { createRoot } from 'react-dom/client'; import { Draw, HostContext } from './features/apps/draw'; import './styles.css'; import './features/channels/workspace.css'; import './features/apps/apps.css'
const shots = ${JSON.stringify(shots)}
createRoot(document.getElementById('root')).render(<div style={{display:'grid',gap:24,padding:20,'--action-height':'36px','--action-padding':'12px'}}>{shots.map((s) => <section key={s.name}><h2 style={{fontSize:14}}>{s.name}</h2><div data-shot={s.name} style={{width:s.view==='room'?720:s.view==='card'?440:240,height:s.view==='room'?560:undefined,position:'relative',background:'var(--background)',border:'1px solid var(--border)'}} className={'sb-app sb-'+s.view}><HostContext value={{server:'',me:s.who,members:s.members,fire:async()=>({}),ask:async()=>undefined}}><Draw node={s.tree}/></HostContext></div></section>)}</div>)`
mkdirSync(out, { recursive: true })
await esbuild.build({ stdin: { contents: entry, resolveDir: join(desktop, 'src'), loader: 'tsx' }, bundle: true, conditions: ['style'], outfile: join(out, 'page.js'), format: 'esm', jsx: 'automatic', define: { 'process.env.NODE_ENV': '"production"', 'import.meta.env': '{}', 'import.meta.url': 'location.href' }, loader: { '.woff2': 'dataurl', '.svg': 'dataurl', '.png': 'dataurl', '.wasm': 'empty', '.onnx': 'empty' }, external: ['*?url', '/brand/*', '*?worker', '*?worker&url'], logLevel: 'error' })
writeFileSync(join(out, 'index.html'), '<!doctype html><meta charset="utf-8"><link rel="stylesheet" href="page.css"><style>html,body{overflow:auto!important;height:auto!important}</style><div id="root"></div><script type="module" src="page.js"></script>')
console.log(`${shots.length} pictures`)
