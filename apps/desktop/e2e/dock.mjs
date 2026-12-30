import { openChannels } from './channels.mjs'
export async function openDock(page) {
  const settings = page.getByRole('button', { name: 'Settings', exact: true })
  await page.locator('.live-workspace').waitFor()
  if (!(await settings.isVisible())) await openChannels(page)
  await settings.waitFor()
  return settings
}
