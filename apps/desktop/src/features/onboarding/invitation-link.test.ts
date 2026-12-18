import { afterEach, expect, it, vi } from 'vitest'
import {
  askHost,
  installationStep,
  invitationLink,
  parseInvitationLink,
  parseServerInvitation,
  invitationInstruction,
} from './invitation-link'
import { parseAddress } from './validation'

const code = 'Qj5aBXoMRZ0rjx2-D4_Gww'
const link = `sideband://join?address=games.example#p.${code}`
const revision = 'a5'.repeat(20)
const installUrl = `https://get.example/download/${revision}/`
afterEach(() => vi.unstubAllEnvs())

it.each([
  ['games.example', '', 'games.example'],
  ['192.168.0.2:5781', '443', '192.168.0.2%3A5781&https=443'],
  ['[2001:db8::1]:65535', '', '%5B2001%3Adb8%3A%3A1%5D%3A65535'],
  ['voice', '8443', 'voice&https=8443'],
])('round trips %s with the code only in the fragment', (address, httpsPort, encoded) => {
  const target = parseAddress(address, httpsPort)
  const value = invitationLink(target, code, 'public')
  expect(value).toBe(`sideband://join?address=${encoded}#p.${code}`)
  const decoded = parseInvitationLink(value)
  expect(decoded).toEqual({ address, httpsPort, code, identity: 'public' })
  expect(parseAddress(decoded.address, decoded.httpsPort)).toEqual(target)
})

it('keeps the host and port the same across a shared address override', () => {
  expect(invitationLink(parseAddress('ss://Games.Example:443'), code, 'public')).toBe(link)
  expect(invitationLink(parseAddress('Games.Example', '', 5781), code, 'public')).toBe(
    `sideband://join?address=games.example%3A5781#p.${code}`,
  )
})

it.each([
  ['games.example', '', 'games.example', ''],
  ['games.example:5781', '443', 'games.example', '5781:'],
  ['games.example', '8443', 'games.example:8443', '443:'],
  ['games.example:5781', '8443', 'games.example:8443', '5781:'],
  ['games.example:8443', '', 'games.example:8443', ''],
])('round trips HTTPS for %s with HTTPS override "%s"', (address, httpsPort, authority, prefix) => {
  const target = parseAddress(address, httpsPort)
  const value = invitationLink(target, code, 'public', { ...target })
  expect(value).toBe(`https://${authority}/join#${prefix}${code}`)
  expect(parseInvitationLink(value)).toEqual({ address, httpsPort, code, identity: 'public' })
  expect(parseInvitationLink(invitationLink(target, code, 'public'))).toEqual(
    parseInvitationLink(value),
  )
})

it('uses a direct link unless the exact public endpoint has been verified', () => {
  const target = parseAddress('games.example')
  expect(invitationLink(target, code, 'public')).toBe(link)
  for (const override of [{ host: 'other.example' }, { port: 1234 }, { httpsPort: 1234 }])
    expect(invitationLink(target, code, 'public', { ...target, ...override })).toBe(link)
})

it('keeps literal addresses and local names out of the web handoff', () => {
  for (const address of [
    'voice',
    'localhost',
    'sub.localhost',
    'voice.local',
    'voice.lan',
    'voice.internal',
    'device.home.arpa',
    '127.0.0.1',
    '192.168.0.1',
    '8.8.8.8',
    '[::1]',
    '[2001:db8::1]',
  ]) {
    const target = parseAddress(address)
    const direct = invitationLink(target, code, 'public', target)
    expect(direct).toMatch(/^sideband:\/\/join\?/)
    expect(parseInvitationLink(direct).address).toBe(address)
    expect(() => parseInvitationLink(`https://${address}/join#${code}`)).toThrow(
      /incomplete or invalid/,
    )
  }
})

it('accepts no alternate authority, target or normalized data in a web invitation', () => {
  for (const prefix of [
    'http://games.example/join#',
    'https://games.example@other.example/join#',
    'https://games.example:password@other.example/join#',
    'https://games.example/join/?redirect=localhost#',
    'https://games.example/join?address=192.168.0.1#',
    'https://games.example/join#127.0.0.1:',
    'https://games.example/join#443:another:',
    'https://games.example/join#65536:',
    'https://games.example/join#0:',
    'https://games.example:0/join#',
    'https://games.example:65536/join#',
    'https://games.example:0443/join#',
    'https://games.example/join#0080:',
    'https://games.example/join#1e3:',
    'https://games.example/join#443:',
    'https://games.example/join#:',
    'https://games.example/else/../join#',
    'https://games.example/jo\nin#',
    'https://games.example/join/',
    'https://game%73.example/join#',
    'https://games.example./join#',
    'https://0x7f000001/join#',
    'https://bad..example/join#',
    'https://bad host/join#',
  ])
    expect(() => parseInvitationLink(prefix + code)).toThrow(
      /^This link is incomplete or invalid\. Ask your host for the full link\.$/,
    )
})

it('rejects other routes, secrets outside the fragment and ambiguous destinations', () => {
  for (const invalid of [
    link.replace('sideband:', 'https:'),
    link.replace('join', 'pair'),
    link.replace('join', 'message'),
    link.replace('join', 'me@join'),
    link.replace('join', 'join:80'),
    link.replace('join', 'join/'),
    link.replace('join', 'join/path/..'),
    link.replace('?', '?code=abc&'),
    link.replace('#', '&address=other.example#'),
    link.replace('#', '&https=80&https=80#'),
    link.replace('#', '&https=0#'),
    link.replace('#', '&https=65536#'),
    link.replace('#', '&code='),
    link.replace('#', `&code=${code}#`),
    link.replace('#', '&pin=trusted#'),
    link.replace('games.example', 'games.example%3A0'),
    link.replace('games.example', 'games.example%3A65536'),
    link.replace('games.example', 'games.example%40other.example'),
    link.replace('games.example', 'games%2Eexample'),
    link.replace('games.example', 'games.exa\nmple'),
    link.replace('games.example', ''),
    link.replace(code, ''),
    link.replace(code, code.slice(1)),
    link.replace(code, code + '='),
    link + '#other',
    link + '&more',
    link + ' '.repeat(512),
  ]) {
    expect(() => parseInvitationLink(invalid)).toThrow(
      /^This link is incomplete or invalid\. Ask your host for the full link\.$/,
    )
  }
})

it('refuses to generate invalid links or echo bad input', () => {
  const target = parseAddress('games.example')
  for (const host of [
    '',
    'a..b',
    'a'.repeat(64),
    '127.1',
    '0x7f000001',
    'a:::b',
    'a%2eb',
    'name@other',
    'secret/path',
    'secret\\host',
    'host\u0000',
    'host\u202E',
  ]) {
    expect(() => invitationLink({ ...target, host }, code, 'public')).toThrow(
      /incomplete or invalid/,
    )
    expect(() =>
      parseInvitationLink(link.replace('games.example', encodeURIComponent(host))),
    ).toThrow(/incomplete or invalid/)
  }
  for (const invalid of [
    '',
    code + 'a',
    code.slice(1) + '+',
    code.slice(1) + '/',
    code.slice(1) + '#',
  ])
    expect(() => invitationLink(target, invalid, 'public')).toThrow(/incomplete or invalid/)
  expect(() => invitationLink({ ...target, port: 0 }, code, 'public')).toThrow()
  expect(() => invitationLink({ ...target, httpsPort: 65536 }, code, 'public')).toThrow()
})

it('includes the full pinned identity in a binary fragment following the 16 code bytes', () => {
  const target = parseAddress('games.example')
  const identity = '00' + 'ab'.repeat(30) + 'ff'
  const value = invitationLink(target, code, identity, target)
  expect(value).toBe(
    'sideband://join?address=games.example#s.Qj5aBXoMRZ0rjx2-D4_GwwCrq6urq6urq6urq6urq6urq6urq6urq6urq6urq6v_',
  )
  expect(parseInvitationLink(value)).toEqual({
    address: target.host,
    httpsPort: '',
    code,
    identity,
  })
  for (const invalid of [
    value.replace('#s.', '#'),
    value.replace('#s.', '#p.'),
    value.slice(0, -1),
    value + '0',
    value.slice(0, -1) + '+',
    link.replace('#p.', '#'),
    link.replace('#p.', '#s.'),
    link.slice(0, -1) + 'B',
    'https://games.example/join#p.' + code,
  ])
    expect(() => parseInvitationLink(invalid)).toThrow(/incomplete or invalid/)
  for (const bad of ['', 'p', 'system', identity.toUpperCase(), identity.slice(1), identity + '0'])
    expect(() => invitationLink(target, code, bad)).toThrow(/incomplete or invalid/)
})

it('parses exactly one complete host message, binding its visible server to the link', () => {
  const full = [
    'Join Night Shift on Sideband',
    askHost,
    invitationInstruction,
    '',
    link,
    '',
    'Server: games.example',
    'Expires: 23 Dec 2026 at 18:00 UTC',
  ].join('\r\n')
  expect(parseServerInvitation(full)).toEqual(parseInvitationLink(link))
  for (const bad of [
    'Server: games.example\nInvite code: ' + code,
    full.replace(link, ''),
    full.replace(askHost, ''),
    full.replace('#p.', '#'),
    full.replace('Server: games.example', 'Server: test.example'),
    full.replace('Server: games.example', 'Server: games.example:443'),
    full + '\n' + link,
    full + '\nInvite code: second',
    full + '\n' + full,
    full.replace('Night Shift', link),
  ])
    expect(() => parseServerInvitation(bad)).toThrow(/incomplete or invalid/)
})

it('accepts one exact installation step without taking any join fields from it', () => {
  vi.stubEnv('VITE_SIDEBAND_INSTALL_URL', installUrl)
  const step = installationStep(link, revision)!
  expect(step.url).toBe(installUrl)
  const full = [
    'Join Night Shift on Sideband',
    step.instruction,
    step.url,
    invitationInstruction,
    link,
    'Server: games.example',
  ].join('\n')
  expect(parseServerInvitation(full)).toEqual(parseInvitationLink(link))
  for (const bad of [
    full.replace(installUrl, ''),
    full.replace(installUrl, link),
    full.replace(installUrl, 'https://games.example/join#' + code),
    full.replace(installUrl, installUrl + '\n' + installUrl),
    full.replace('get.example', 'get.example.other'),
    full.replace(revision, revision.slice(0, 8) + '0'.repeat(32)),
    full.replace(installUrl, installUrl + '?address=other.example'),
    full.replace(installUrl, installUrl + '#' + code),
    full.replace(step.instruction, askHost),
    full.replace(link, 'https://games.example/join#' + code),
    full.replace(link, installUrl),
  ])
    expect(() => parseServerInvitation(bad)).toThrow(/incomplete or invalid/)
  vi.stubEnv('VITE_SIDEBAND_INSTALL_URL', '')
  expect(() => parseServerInvitation(full)).toThrow(/incomplete or invalid/)
})

it('keeps unsafe or malformed build settings out of invitations', () => {
  for (const bad of [
    '',
    'not a URL',
    installUrl.replace('https:', 'http:'),
    installUrl.replace('get.example', 'someone@get.example'),
    installUrl.replace('get.example', 'get.example:8080'),
    installUrl.replace('get.example', 'host.local'),
    installUrl.replace('download', 'unreviewed'),
    installUrl.replace('download', 'tmp/../download'),
    installUrl.replace(revision, revision.slice(0, 8)),
    installUrl + '?key=' + code,
    installUrl + '#' + code,
  ]) {
    vi.stubEnv('VITE_SIDEBAND_INSTALL_URL', bad)
    expect(installationStep(link, revision)).toEqual({ instruction: askHost, url: null })
  }
})
