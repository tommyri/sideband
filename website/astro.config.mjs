import { defineConfig } from 'astro/config'
import starlight from '@astrojs/starlight'
import { writeUserGuide } from './user-guide.mjs'

writeUserGuide()

const guide = (name) => `docs/server/${name}`
const app = (name) => `docs/app/${name}`

export default defineConfig({
  site: 'https://sideband.social',
  integrations: [starlight({
    title: 'Sideband',
    description: 'Voice and text chat for you and your friends, on a server that one of you runs.',
    logo: { src: './src/assets/mark.svg' },
    favicon: '/favicon.svg',
    social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/tommyri/sideband' }],
    editLink: { baseUrl: 'https://github.com/tommyri/sideband/edit/main/website/' },
    components: { PageFrame: './src/components/PageFrame.astro', Banner: './src/components/Banner.astro' },
    head: [{ tag: 'meta', attrs: { property: 'og:image', content: 'https://sideband.social/preview.jpg' } }],
    customCss: ['./src/styles/docs.css'],
    sidebar: [
      { label: 'All docs', link: '/docs/' },
      {
        label: 'Use Sideband',
        collapsed: true,
        items: [
          'docs/app',
          { label: 'Get started', items: ['join', 'profiles'].map(app) },
          { label: 'Talk and share', items: ['voice', 'screen-sharing', 'audio', 'push-to-talk'].map(app) },
          { label: 'Chat', items: ['messages', 'links', 'emoji', 'notifications', 'apps', 'activity'].map(app) },
          { label: 'The app', items: ['display', 'stats', 'shortcuts', 'updates', 'help'].map(app) },
          { label: 'For administrators', items: ['administration', 'channels', 'roles'].map(app) },
        ],
      },
      {
        label: 'Run a server',
        collapsed: true,
        items: [
          { label: 'Install', items: ['', 'docker', 'systemd', 'nginx', 'first-steps'].map((n) => n ? guide(n) : 'docs/server') },
          { label: 'Set up', items: ['network', 'certificates', 'configuration', 'integrations'].map(guide) },
          { label: 'Run it', items: ['people', 'storage', 'backups', 'upgrades', 'moving', 'monitoring', 'security'].map(guide) },
          { label: 'Look it up', items: ['commands', 'troubleshooting'].map(guide) },
        ],
      },
    ],
  })],
})
