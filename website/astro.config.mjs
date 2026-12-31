import { defineConfig } from 'astro/config'
import starlight from '@astrojs/starlight'

const guide = (name) => `docs/server/${name}`

export default defineConfig({
  site: 'https://sideband.social',
  integrations: [starlight({
    title: 'Sideband',
    description: 'Voice and text chat for you and your friends, on a server that one of you runs.',
    logo: { src: './src/assets/mark.svg' },
    favicon: '/favicon.svg',
    social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/tommyri/sideband' }],
    editLink: { baseUrl: 'https://github.com/tommyri/sideband/edit/main/website/' },
    customCss: ['./src/styles/docs.css'],
    sidebar: [
      { label: 'All docs', link: '/docs/' },
      { label: 'Install', items: ['', 'docker', 'systemd', 'nginx', 'first-steps'].map((n) => n ? guide(n) : 'docs/server') },
      { label: 'Set up', items: ['network', 'certificates', 'configuration', 'integrations'].map(guide) },
      { label: 'Run it', items: ['people', 'storage', 'backups', 'upgrades', 'moving', 'monitoring', 'security'].map(guide) },
      { label: 'Look it up', items: ['commands', 'troubleshooting'].map(guide) },
    ],
  })],
})
