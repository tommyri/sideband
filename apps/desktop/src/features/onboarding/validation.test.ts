import { describe, expect, it } from 'vitest'
import examples from '../../../../../crates/ss-core/data/username-tests.json'
import sequences from '../../../../../crates/ss-core/data/username-emoji.txt?raw'
import ssNet from '../../../../../crates/ss-net/src/lib.rs?raw'
import { accountErrors, parseAddress, usernameTypingIssue } from './validation'

// The server's QUIC and HTTPS default, read from the Rust source so the two
// cannot drift apart.
const serverDefault = Number(ssNet.match(/pub const DEFAULT_PORT: u16 = (\d+);/)?.[1])

describe('default port', () => {
  it('is ss_net::DEFAULT_PORT for QUIC and HTTPS when the address has none', () => {
    expect(serverDefault).toBeGreaterThan(0)
    expect(parseAddress('voice.example.com')).toEqual({
      host: 'voice.example.com',
      port: serverDefault,
      httpsPort: serverDefault,
    })
  })
  it('keeps a typed port, as saved addresses have', () => {
    expect(parseAddress('host:5781')).toEqual({ host: 'host', port: 5781, httpsPort: 5781 })
  })
})

describe('username while typing', () => {
  it('accepts allowed characters and leaves a short name for submit', () => {
    expect(usernameTypingIssue('')).toBeUndefined()
    expect(usernameTypingIssue('t')).toBeUndefined()
    expect(usernameTypingIssue('desk.mix_2')).toBeUndefined()
    expect(accountErrors('t', false, '').username).toContain('3–32')
  })
  it.each(examples.valid)('accepts %s like the server', (name) => {
    expect(usernameTypingIssue(name)).toBeUndefined()
    expect(accountErrors(name, false, '')).toEqual({})
  })
  it.each(examples.invalid)('rejects %s like the server', (name) => {
    expect(accountErrors(name, false, '').username).toBeTruthy()
  })
  it('counts each emoji as one character', () => {
    for (const emoji of sequences.trim().split(/\r?\n/)) {
      expect(accountErrors(emoji.repeat(32), false, ''), emoji).toEqual({})
    }
    const longest = '👩🏾‍❤️‍💋‍👨🏻'
    expect(accountErrors(longest.repeat(32), false, '')).toEqual({})
    expect(accountErrors(longest.repeat(33), false, '').username).toBeTruthy()
    expect(usernameTypingIssue('ab' + '\u0301'.repeat(1200))).toBeTruthy()
  })
  it('names what is not allowed', () => {
    expect(usernameTypingIssue('tommy riska')).toContain('spaces')
    expect(usernameTypingIssue('tom-my!')).toContain('“-” “!” can’t be used')
    expect(usernameTypingIssue('a'.repeat(33))).toContain('32 characters')
  })
  it('gives the same reason on submit', () => {
    expect(accountErrors('tom-my', false, '').username).toBe(usernameTypingIssue('tom-my'))
  })
})
