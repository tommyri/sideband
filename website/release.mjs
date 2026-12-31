// Writes src/release.json, which the download page is made from. Run it after a release is out:
//   node release.mjs 0.1.4-alpha.11
// It downloads the installers, and stops if a checksum or signature is wrong. Needs `gh`, signed in.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { verifyUpdaterSignature } from '../scripts/release-desktop.mjs'

const version = process.argv[2]
if (!version) throw new Error('Usage: node release.mjs VERSION')
const repo = 'repos/tommyri/sideband/releases'
const gh = (...args) => execFileSync('gh', ['api', ...args], { maxBuffer: 2 ** 29, stdio: ['ignore', 'pipe', 'inherit'] })
const publicKey = readFileSync(path.join(import.meta.dirname, 'public/sideband.pub')).toString('base64')
const { assets } = JSON.parse(gh(`${repo}/tags/v${version}`))
const download = (name) => {
  const asset = assets.find((item) => item.name === name)
  if (!asset) throw new Error(`The release has no ${name}`)
  return gh('-H', 'Accept: application/octet-stream', `${repo}/assets/${asset.id}`)
}

const files = []
for (const [system, endings] of [['windows-x64', ['-setup.exe', '.msi']], ['macos-arm64', ['.dmg', '.app.tar.gz']]]) {
  const prefix = `Sideband-${version}-${system}`
  const info = JSON.parse(download(`${prefix}-build-info.json`))
  for (const ending of endings) {
    const name = prefix + ending
    const bytes = download(name)
    const sha256 = createHash('sha256').update(bytes).digest('hex')
    if (info.artifacts.find((item) => item.file === name)?.sha256 !== sha256) throw new Error(`Wrong checksum: ${name}`)
    // Alpha.10 has no .minisig files, and its .dmg isn't signed. Later versions must have them all.
    const signature = version === '0.1.4-alpha.10'
      ? info.updater.find((item) => item.file.endsWith(ending))?.signature
      : download(`${name}.minisig`).toString('base64')
    if (signature) verifyUpdaterSignature({ bytes, signature, publicKey, version })
    files.push({ name, size: bytes.length, sha256, signature: signature && Buffer.from(signature, 'base64').toString() })
  }
}
writeFileSync(path.join(import.meta.dirname, 'src/release.json'), JSON.stringify({ version, files }, null, 2) + '\n')
console.log(files.map((file) => `${file.signature ? 'signature and checksum' : 'checksum'} OK  ${file.name}`).join('\n'))
