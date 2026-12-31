// Makes the pages under /docs/app/ from docs/user-guide.md, which the desktop app
// links to on GitHub. That file stays the only copy of the text.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import GithubSlugger from 'github-slugger'

const repo = 'https://github.com/tommyri/sideband/blob/main/'
const source = path.join(import.meta.dirname, '../docs/user-guide.md')
const target = path.join(import.meta.dirname, 'src/content/docs/docs/app')

// Each page lists the headings it takes, in the order they are shown. A heading that
// isn't listed stays below the one before it in the guide.
const pages = [
  { slug: 'join', title: 'Join a server', description: 'Accept an invitation, manage your servers on Home and choose what opens on launch.', takes: ['Add a server', 'After joining', 'Manage servers on Home', 'Choose what opens on launch'] },
  { slug: 'profiles', title: 'Profiles and devices', description: 'Your profile and photo, more computers, sync, backups and lost devices.', takes: ['Use a Sideband profile on Mac or Windows', 'Use the same profile on another computer', 'Manage profiles on this computer', 'Remove a lost computer'] },
  { slug: 'voice', title: 'Talk', description: 'Join a voice room, choose how you talk and change how loud others are.', takes: ['Talk'] },
  { slug: 'screen-sharing', title: 'Share and watch screens', description: 'Share a screen or window with sound, pause it, and watch what others share.', takes: ['Share a screen or window', 'Pause or change what you share', 'Watch a screen share'] },
  { slug: 'audio', title: 'Audio settings', description: 'Check your headset, choose devices and set sensitivity and noise suppression.', takes: ['Audio settings'] },
  { slug: 'push-to-talk', title: 'Push-to-talk outside the app', description: 'Use your push-to-talk key in games, and the permissions it needs.', takes: ['Push-to-talk outside the app'] },
  { slug: 'messages', title: 'Messages', description: 'Write and find messages, share files and links, and use emoji and reactions.', takes: ['Chat, messages and notifications', 'Reply, edit and delete', 'Pinned messages', 'Pictures and video', 'GIFs', 'Links', 'Files', 'Emoji', 'Reactions', 'Direct messages', 'See who is here'] },
  { slug: 'notifications', title: 'Notifications and sounds', description: 'What the dots and numbers mean, and which alerts and sounds you get.', takes: ['Notifications and sounds', 'Unread messages'] },
  { slug: 'apps', title: 'Use apps', description: 'Take part in the apps on a server, and chat about them.', takes: ['Use an app', 'Chat in an app', 'Posts from an app'] },
  { slug: 'display', title: 'Display settings', description: 'Theme, text size, time format and automatic media.', takes: ['Display settings'] },
  { slug: 'stats', title: 'Your stats', description: 'What Sideband counts for you, who can see it and how to turn it off.', takes: ['Your stats'] },
  { slug: 'shortcuts', title: 'Keyboard shortcuts', description: 'Every built-in shortcut in the app.', takes: ['Keyboard shortcuts'] },
  { slug: 'updates', title: 'Updates', description: 'Check for a new version and install it.', takes: ['Updates'] },
  { slug: 'help', title: 'Fix a problem', description: 'What to try when you can’t connect, and how to report a problem.', takes: ['Connection help', 'Report a problem'] },
  { slug: 'administration', title: 'Server administration', description: 'Who can join, the Welcome page, emoji and apps, for administrators.', takes: ['For administrators', 'Who can join', 'Customize Welcome', 'Edit settings with another administrator', 'Manage custom emoji', 'Install an app'] },
  { slug: 'channels', title: 'Channels and rooms', description: 'Create and arrange channels, make private rooms and set slow mode.', takes: ['Create a channel from the list', 'Organize channels and categories', 'Manage a room', 'Set slow mode'] },
  { slug: 'roles', title: 'Roles and moderation', description: 'Give someone a role, limit a channel, time out a member and move people in voice.', takes: ['How roles work', 'Give someone a Moderator role', 'Change access to one channel', 'Time out a member', 'Move members between voice rooms'] },
]

// Parts of the self-hosting guide that have a page here.
const onSite = {
  'self-hosting.md#optional-gif-search': '/docs/server/integrations/',
  'self-hosting.md#upload-storage-and-retention': '/docs/server/storage/',
  'self-hosting.md#running-server-commands': '/docs/server/commands/',
}

export function writeUserGuide() {
  const owner = new Map(pages.flatMap((page) => page.takes.map((heading) => [heading, page])))
  const slugger = new GithubSlugger()
  const sections = new Map() // listed heading → { level, lines }
  const anchors = new Map() // anchor → { page, heading }
  let current
  let fenced = false
  for (const line of readFileSync(source, 'utf8').split('\n')) {
    if (line.startsWith('```')) fenced = !fenced
    const [, marks, heading] = (!fenced && /^(#+) (.+)$/.exec(line)) || []
    if (heading) {
      if (owner.has(heading)) sections.set(heading, (current = { page: owner.get(heading), lines: [] }))
      else if (marks.length === 2) console.warn(`"${heading}" in docs/user-guide.md has no page of its own and stays below the part before it. Add it to website/user-guide.mjs.`)
      const anchor = slugger.slug(heading.replaceAll('*', ''))
      if (current) anchors.set(anchor, { page: current.page, heading })
      // The page title takes the place of its first heading.
      if (current?.page.takes[0] !== heading) current?.lines.push(`${'#'.repeat(Math.max(2, marks.length - 1))} ${heading}`)
    } else current?.lines.push(line) // The introduction is written by hand in index.mdx.
  }
  const link = (href) => {
    if (/^[a-z]+:/.test(href)) return href
    if (onSite[href]) return onSite[href]
    if (!href.startsWith('#')) return new URL(href, `${repo}docs/`).href
    const to = anchors.get(href.slice(1))
    if (!to) throw new Error(`docs/user-guide.md links to ${href}, which isn't there.`)
    return `/docs/app/${to.page.slug}/${to.page.takes[0] === to.heading ? '' : href}`
  }
  mkdirSync(target, { recursive: true })
  for (const file of readdirSync(target)) if (file.endsWith('.md')) rmSync(path.join(target, file))
  for (const { slug, title, description, takes } of pages) {
    const text = takes.map((heading) => {
      if (!sections.has(heading)) throw new Error(`docs/user-guide.md has no heading "${heading}". Correct it in website/user-guide.mjs.`)
      return sections.get(heading).lines.join('\n').trim()
    }).join('\n\n').replace(/\]\(([^)\s]+)\)/g, (_, href) => `](${link(href)})`)
    const front = { title, description, editUrl: 'https://github.com/tommyri/sideband/edit/main/docs/user-guide.md' }
    writeFileSync(path.join(target, `${slug}.md`), `---\n${Object.entries(front).map(([key, value]) => `${key}: ${JSON.stringify(value)}`).join('\n')}\n---\n\n${text}\n`)
  }
}
