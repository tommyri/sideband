export async function openDock(page) {
  const settings = page.getByRole('button', { name: 'Settings', exact: true })
  await page.locator('.live-workspace').waitFor()
  if (!(await settings.isVisible()))
    await page.getByRole('button', { name: 'Channels', exact: true }).press('Enter')
  await settings.waitFor()
  return settings
}
