// Makes the pages under /docs/app/ from docs/user-guide.md, which the desktop app
// links to on GitHub. That file stays the only copy of the text.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import GithubSlugger from 'github-slugger'

const repo = 'https://github.com/tommyri/sideband/blob/main/'
const source = path.join(import.meta.dirname, '../docs/user-guide.md')
const target = path.join(import.meta.dirname, 'src/content/docs/docs/app')

// Every "## " heading in the guide is a page.
const pages = {
  'Join a server': { slug: 'join', description: 'Accept an invitation, find your way around and choose what opens on launch.' },
  'Profiles and devices': { slug: 'profiles', description: 'Your name and photo, backups, more computers and lost devices.' },
  Talk: { slug: 'voice', description: 'Join a voice room, choose how you talk and change how loud others are.' },
  'Screen sharing': { slug: 'screen-sharing', description: 'Share a screen or window with sound, and watch what others share.' },
  'Audio settings': { slug: 'audio', description: 'Check your headset, adjust the sensitivity and remove noise.' },
  'Push-to-talk in games': { slug: 'push-to-talk', description: 'Use your key while a game is in front, and fix it when it doesn’t work.' },
  Messages: { slug: 'messages', description: 'Write, find and pin messages, and share files.' },
  'Links and previews': { slug: 'links', description: 'What a link card shows, and how to hide it.' },
  'Emoji and reactions': { slug: 'emoji', description: 'Use emoji, react to messages and add your own.' },
  'Notifications and sounds': { slug: 'notifications', description: 'What the dots and numbers mean, and which alerts you get.' },
  Apps: { slug: 'apps', description: 'Take part in the apps on a server.' },
  'Show what you’re doing': { slug: 'activity', description: 'Tell your friends what you’re up to, or share the game you’re playing.' },
  'Display settings': { slug: 'display', description: 'Theme, text size, time format and automatic media.' },
  'Your stats': { slug: 'stats', description: 'What Sideband counts for you, and how to turn it off.' },
  'Keyboard shortcuts': { slug: 'shortcuts', description: 'Every built-in shortcut in the app.' },
  Updates: { slug: 'updates', description: 'Check for a new version and install it.' },
  'Fix a problem': { slug: 'help', description: 'What to try when something doesn’t work, and how to report it.' },
  'Server administration': { slug: 'administration', description: 'Who can join, the Welcome page, emoji and apps.' },
  'Channels and rooms': { slug: 'channels', description: 'Create and arrange channels, and make private rooms.' },
  'Roles and moderation': { slug: 'roles', description: 'Make someone a moderator, limit a channel, and time out or move people.' },
}

// Parts of the self-hosting guide that have a page here.
const onSite = {
  'self-hosting.md#optional-gif-search': '/docs/server/integrations/',
  'self-hosting.md#upload-storage-and-retention': '/docs/server/storage/',
  'self-hosting.md#running-server-commands': '/docs/server/commands/',
}

export function writeUserGuide() {
  const slugger = new GithubSlugger()
  const anchors = new Map() // anchor → address
  const found = []
  let fenced = false
  for (const line of readFileSync(source, 'utf8').split('\n')) {
    if (line.startsWith('```')) fenced = !fenced
    const [, marks, heading] = (!fenced && /^(#+) (.+)$/.exec(line)) || []
    const anchor = heading && slugger.slug(heading)
    if (marks === '##') {
      if (!pages[heading]) throw new Error(`"${heading}" in docs/user-guide.md has no page. Add it to website/user-guide.mjs.`)
      found.push({ title: heading, ...pages[heading], lines: [] })
      anchors.set(anchor, `/docs/app/${pages[heading].slug}/`)
      continue
    }
    const page = found.at(-1)
    if (!page) continue // The introduction is written by hand in index.mdx.
    if (heading) anchors.set(anchor, `/docs/app/${page.slug}/#${anchor}`)
    page.lines.push(heading ? line.slice(1) : line)
  }
  const link = (href) => {
    if (/^[a-z]+:/.test(href)) return href
    if (onSite[href]) return onSite[href]
    if (!href.startsWith('#')) return new URL(href, `${repo}docs/`).href
    if (!anchors.has(href.slice(1))) throw new Error(`docs/user-guide.md links to ${href}, which isn't there.`)
    return anchors.get(href.slice(1))
  }
  mkdirSync(target, { recursive: true })
  for (const file of readdirSync(target)) if (file.endsWith('.md')) rmSync(path.join(target, file))
  for (const { slug, title, description, lines } of found) {
    const text = lines.join('\n').trim().replace(/\]\(([^)\s]+)\)/g, (_, href) => `](${link(href)})`)
    const front = { title, description, editUrl: 'https://github.com/tommyri/sideband/edit/main/docs/user-guide.md' }
    writeFileSync(path.join(target, `${slug}.md`), `---\n${Object.entries(front).map(([key, value]) => `${key}: ${JSON.stringify(value)}`).join('\n')}\n---\n\n${text}\n`)
  }
}
