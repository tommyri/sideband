import { foldChannels, openChannels } from './channels.mjs'
import { checkServerHome, checkEnrollment, checkHomeManagement } from './server-home.mjs'
import { checkLocalProfiles } from './local-profiles.mjs'
import { checkServerAccess } from './server-access.mjs'
import { checkSyncServers } from './sync-servers.mjs'
import { checkRoleLevels } from './role-levels.mjs'
import { chooseTool, checkAdministration } from './administration.mjs'
import { checkMemberAccess } from './member-access.mjs'
import { checkOfflineAdministration } from './offline-administration.mjs'
import { checkNavigation } from './navigation.mjs'
import { checkMemberPicture } from './member-picture.mjs'
import { checkPanelEdges } from './panel-edges.mjs'
import { checkHeaderGaps, checkNarrowKeyReminder, checkSmallWindows } from './small-windows.mjs'
import { checkActivity } from './activity.mjs'
import { checkOwnConversation } from './own-conversation.mjs'
import { checkOrganization } from './organization.mjs'
import { checkFieldAlignment } from './field-alignment.mjs'
import { checkSearchDismissal } from './search-dismissal.mjs'
import { checkPins, checkPinStates } from './pins.mjs'
import { checkSettingsReset } from './settings-reset.mjs'
import {
  checkStats,
  checkStatsEmpty,
  checkStatsProfiles,
  checkStatsReview,
  checkStatsReviewLate,
  checkStatsReviewLeft,
  checkYearPicture,
  checkYearReview,
  checkYearReviewLate,
  checkYearReviewLeft,
  checkStatsScreen,
} from './stats.mjs'
import { checkSettingsSpacing } from './settings-spacing.mjs'
import { openDock } from './dock.mjs'
import './web-invitation.mjs'
import './apps.mjs'
import './install.mjs'
import './krillion.mjs'
import './places.mjs'
import './scenes.mjs'
import assert from 'node:assert/strict'
import { after, before } from 'node:test'
import { test } from './shard.mjs'
import { chromium } from 'playwright'
import { noTouching } from './touching.mjs'
import { preview } from 'vite'
import { connectRoom } from './connected-room.mjs'
import {
  checkInvitation,
  checkWebHandoff,
  checkConnectionHelp,
  checkProfileRetry,
  checkAddress,
  checkStartupLink,
  checkPairingFirst,
} from './invitation.mjs'
import { checkPreferredServer, checkSavedRetry } from './preferred-server.mjs'
import { checkHeadset } from './headset.mjs'
import { checkBackupReminder } from './backup-reminder.mjs'
import { checkDisplay, checkLightSurfaces } from './display.mjs'
import { checkDiagnostics, checkProblemReport } from './diagnostics.mjs'
import { setupViewer, checkViewer, checkPopup, checkGroup, checkStrip } from './viewer.mjs'
import { checkPicker, checkLiveQuality, checkPreparation } from './share-picker.mjs'
import { checkRicherChat } from './richer-chat.mjs'
import { checkFollowing, checkFollowingPastNotice, checkNewLine } from './following.mjs'
import { checkPostCards } from './post-cards.mjs'
import { checkCardPreview } from './card-preview.mjs'
import { checkGroupAndFollow } from './group-and-follow.mjs'
import { checkAttachments } from './attachments.mjs'
import { checkNativePicker } from './native-picker.mjs'
import {
  checkGameLinks,
  checkLinkDetails,
  checkLinkImages,
  checkMediaLinks,
} from './link-images.mjs'
import { checkSlowUpload } from './slow-upload.mjs'
import { checkEmojiSuggestions, checkInlineEmoji } from './inline-emoji.mjs'
import { checkTextModeration } from './text-moderation.mjs'
import { checkStorage } from './upload-storage.mjs'
import { checkWelcomePage } from './welcome-page.mjs'
import { checkVoiceMessages, voiceSizes } from './voice-messages.mjs'
import {
  checkFullComposer,
  checkVoiceAtStartup,
  checkVoicePages,
  pageSizes,
  topBars,
} from './voice-pages.mjs'
import { liveSettings } from './live-settings.mjs'

const roomName = 'Field recording and late-night listening with the whole production crew'
const draft = 'I can bring the recorder.\nMeet you by the north entrance.'
let browser, server
before(async () => {
  server = await preview({ preview: { host: '127.0.0.1', port: 0, open: false } })
  browser = noTouching(await chromium.launch())
})
after(async () => {
  try {
    await browser?.close()
  } finally {
    await server?.close()
  }
})

for (const viewport of [
  { width: 380, height: 680 },
  { width: 1440, height: 900 },
])
  test(`administrators remove a device and an account at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkMemberAccess(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`richer chat respects device privacy, motion and reply drafts at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkRicherChat(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`the newest message stays in view as link cards arrive at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkFollowing(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`the newest message stays in view as the backup notice comes and goes at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkFollowingPastNotice(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      openGeneral,
    )
  })
  test(`the New messages line goes once it has been seen at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkNewLine(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`cards in posts at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkPostCards(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`grouped posts and following a topic at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkGroupAndFollow(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`previewing a card and sending a test at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkCardPreview(page, 'http://127.0.0.1:' + server.httpServer.address().port, member)
  })
  test(`Open registration and optional server password at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkServerAccess(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`unified administration preserves section drafts at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkAdministration(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`damaged settings are named at startup and on their pages at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkSettingsReset(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`stats are announced once and can be turned off and deleted at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStats(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`stats are kept for each profile at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsProfiles(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`stats are shown for each month and year at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsScreen(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`an empty stats screen says so at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsEmpty(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the half-year review of stats is told in scenes at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsReview(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the half-year review of stats leaves out what is not there at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsReviewLate(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the half-year review of stats can wait at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkStatsReviewLeft(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the year in review is told as a ride at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkYearReview(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the year in review leaves out what is not there at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkYearReviewLate(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`the year in review can wait at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkYearReviewLeft(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`a picture of the year is saved and copied at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkYearPicture(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`administration edits survive a lost connection at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkOfflineAdministration(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Profile sync removal and explicit deletion at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkSyncServers(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`live voice volume in People and Members at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(3500)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      scopedViews: true,
      members: [
        member('jules', 'Jules'),
        { ...member('owen', 'Owen'), volume: 80 },
        { ...member('mina', 'Mina'), roleName: 'Admin', rolePosition: 2 },
      ],
      occupants: [{ userId: 'mina', channelId: 'voice' }],
    })
    await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
    await page.getByRole('button', { name: 'Return to Green Room', exact: true }).click()
    await page.getByRole('button', { name: 'People in voice', exact: true }).click()
    const tile = page.locator('.tile-member', { hasText: 'Mina' })
    await tile.click()
    await page.getByRole('menuitem', { name: 'View profile' }).click()
    const dialog = page.getByRole('dialog', { name: 'Mina', exact: true })
    const slider = dialog.getByRole('slider', { name: 'Playback volume' })
    const button = (name) => dialog.getByRole('button', { name, exact: true })
    await slider.waitFor()
    await page.evaluate(() => document.fonts.ready)
    if (process.env.VOLUME_SHOT)
      await page.screenshot({ path: `${process.env.VOLUME_SHOT}-${viewport.width}.png` })
    assert.equal(
      await dialog.locator('.member-menu-body').evaluate((el) => el.scrollHeight - el.clientHeight),
      0,
    )
    assert.equal(await dialog.getByText(/Move to|Move member|Apply volume/).count(), 0)
    const track = await slider.boundingBox()
    await page.mouse.move(track.x + track.width / 2, track.y + track.height / 2)
    await page.mouse.down()
    await page.mouse.move(track.x + 9 + (track.width - 18) * 0.325, track.y + track.height / 2, {
      steps: 8,
    })
    await page.waitForFunction(() =>
      window.memberActions.some((a) => a.action === 'previewVolume' && a.volume === 65),
    )
    assert.ok(
      await page.evaluate(() =>
        window.memberActions.every(
          (a) => a.action === 'previewVolume' && a.playbackSession === 'test-call',
        ),
      ),
    )
    await page.mouse.up()
    await page.waitForFunction(() => window.memberActions.at(-1)?.action === 'volume')
    await slider.press('ArrowLeft')
    await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'detached' })
    await page.waitForFunction(
      () =>
        window.memberActions.at(-1)?.action === 'volume' &&
        window.memberActions.at(-1)?.volume === 60,
    )
    assert.deepEqual(
      await page.evaluate(() =>
        window.memberActions.filter((a) => a.action === 'volume').map((a) => a.volume),
      ),
      [65, 60],
    )
    await page.getByRole('button', { name: 'Members', exact: true }).click()
    await page
      .getByRole('complementary', { name: 'Members' })
      .getByRole('button', { name: /Mina/ })
      .first()
      .click()
    await page.getByRole('menuitem', { name: 'View profile' }).click()
    assert.equal(await slider.inputValue(), '60')
    await button('Mute for me').click()
    await button('Unmute for me').waitFor()
    await button('Reset to 100%').click()
    await page.waitForFunction(
      () =>
        window.memberActions.at(-1)?.action === 'volume' &&
        window.memberActions.at(-1)?.volume === 100,
    )
    assert.equal(await slider.inputValue(), '100')
    assert.ok(await button('Unmute for me').isEnabled())
    await button('Close member actions').click()
    await page.getByRole('button', { name: 'Close members' }).click()
    await (await openDock(page)).click()
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
    const sections = settings.getByRole('combobox', { name: 'Settings section' })
    if (await sections.isVisible()) await sections.selectOption({ label: 'Audio' })
    else await settings.getByRole('button', { name: 'Audio', exact: true }).click()
    await settings.getByRole('button', { name: 'Advanced audio' }).click()
    await settings.locator('summary', { hasText: 'Network and playback' }).click()
    const owen = settings.getByRole('slider', { name: 'Volume for owen' })
    assert.equal(await owen.inputValue(), '80')
    await owen.press('ArrowLeft')
    await page.waitForFunction(() =>
      window.memberActions.some(
        (a) => a.action === 'previewVolume' && a.userId === 'owen' && a.volume === 75,
      ),
    )
    await settings.getByRole('button', { name: 'Reset all per-user volumes' }).click()
    await page.waitForFunction(() =>
      window.memberActions.some(
        (a) => a.action === 'volume' && a.userId === 'owen' && a.volume === 100,
      ),
    )
    assert.deepEqual(
      await page.evaluate(() =>
        window.memberActions
          .filter((a) => a.userId === 'owen' && a.action === 'volume')
          .map((a) => a.volume),
      ),
      [75, 100],
    )
  })
  test(`Default role levels at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkRoleLevels(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Settings and Roles spacing at ${viewport.width}px and 125% size`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkSettingsSpacing(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      assertReachable,
    )
  })
  test(`Closing Search from a channel preserves the conversation at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName: 'Green Room', startInVoice: false })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await checkSearchDismissal(page, openGeneral)
  })
  test(`Pinned messages at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkPins(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
      assertReachable,
    )
  })
  test(`Search and Move field alignment at ${viewport.width}px and 125% size`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkFieldAlignment(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      assertReachable,
    )
  })
  test(`Inbox and sidebar dragging at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkNavigation(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`Activity and games at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkActivity(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`Message yourself at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkOwnConversation(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`A member’s picture opens larger at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkMemberPicture(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  test(`Organize channels by dragging at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkOrganization(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      member,
      openGeneral,
    )
  })
  for (const check of [
    checkInvitation,
    checkWebHandoff,
    checkConnectionHelp,
    checkProfileRetry,
    checkAddress,
    checkStartupLink,
    checkPairingFirst,
  ]) {
    test(`Invitation delivery ${check.name} at ${viewport.width}px`, async (t) => {
      const page = await browser.newPage({ viewport })
      t.after(() => page.close())
      page.setDefaultTimeout(5000)
      await check(page, 'http://127.0.0.1:' + server.httpServer.address().port)
    })
  }
  const diagnosticsSize = viewport.width === 760 ? viewport : { width: 960, height: 704 }
  test(`Problem reports preserve a private snapshot at ${diagnosticsSize.width}px`, async (t) => {
    const page = await browser.newPage({ viewport: diagnosticsSize })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkProblemReport(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Local headset check from Welcome and Settings at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkHeadset(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Saved connection retries the same membership at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkSavedRetry(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Preferred server opens Welcome after explicit recovery at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkPreferredServer(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Backup reminder follows delivery and preserves the next draft at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkBackupReminder(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
}

test('Upload storage reviews retention and private cleanup before committing', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkStorage(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

test('thumbnail strip suspends only scrolled-out players', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkStrip(page, 'http://127.0.0.1:' + server.httpServer.address().port, member)
})

test('each window loads only its own script and stylesheet', async (t) => {
  const page = await browser.newPage()
  t.after(() => page.close())
  const url = 'http://127.0.0.1:' + server.httpServer.address().port
  for (const [path, own] of [
    ['/', 'index'],
    ['/viewer.html', 'viewer'],
    ['/diagnostics.html', 'diagnostics'],
  ]) {
    const loaded = []
    const record = (request) => {
      const file = new URL(request.url()).pathname.match(/([^/]+)-[^/]{8}\.(js|css)$/)
      if (file) loaded.push(file[1] + '.' + file[2])
    }
    page.on('request', record)
    await page.goto(url + path)
    page.off('request', record)
    assert.deepEqual(loaded.sort(), [own + '.css', own + '.js'])
    // The theme is set while the native window is still hidden.
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark')
  }
})

test('pop-out has an independent toolbar and hands the same share back', async (t) => {
  const page = await browser.newPage({ viewport: { width: 960, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkPopup(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

for (const viewport of [
  { width: 608, height: 480 },
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`Share picker recovery and focus spacing at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkPreparation(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
}

test('Live share privacy controls stay reachable at 125% size', async (t) => {
  const page = await browser.newPage({ viewport: { width: 608, height: 480 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkLiveQuality(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

test('Share picker supports keyboard selection and per-server options at 125% size', async (t) => {
  const page = await browser.newPage({ viewport: { width: 608, height: 480 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkPicker(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`Live share quality switches only after success at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkLiveQuality(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(`Uploads keep running while another channel is open at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkSlowUpload(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`Link images open in the viewer at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkLinkImages(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`Media cards, hidden links and Copy link at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkMediaLinks(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`Games, items and mods have cards of their own at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkGameLinks(page, 'http://127.0.0.1:' + server.httpServer.address().port, openGeneral)
  })
  test(`Link cards show icons, dates, facts and files at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkLinkDetails(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      openGeneral,
    )
  })
  test(`Chat attachments preview, browse and download at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkAttachments(
      page,
      'http://127.0.0.1:' + server.httpServer.address().port,
      openGeneral,
    )
  })
}
test('File fields open the native dialog when Sideband runs as administrator', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkNativePicker(
    page,
    'http://127.0.0.1:' + server.httpServer.address().port,
    openGeneral,
    openAudioSettings,
  )
})

// A locator click can scroll a clipped control into view. Check the original viewport first.
async function assertReachable(control) {
  assert.ok(await control.isEnabled(), 'Control must be enabled')
  const result = await control.evaluate(async (element) => {
    // The panel slides into its final position. Wait without scrolling it.
    const panel = element.closest('.workspace-panel')
    if (panel) await Promise.all(panel.getAnimations().map((animation) => animation.finished))
    const { left, top, right, bottom, width, height } = element.getBoundingClientRect()
    const hit = document.elementFromPoint(left + width / 2, top + height / 2)
    return {
      label: element.getAttribute('aria-label') || element.textContent,
      inside:
        width > 0 &&
        height > 0 &&
        left >= 0 &&
        top >= 0 &&
        right <= innerWidth &&
        bottom <= innerHeight,
      clickable: element.contains(hit),
    }
  })
  assert.ok(result.inside && result.clickable, JSON.stringify(result))
}

async function assertActionPair(first, second, width, height, gap = 8) {
  const metrics = (control) =>
    control.evaluate((el) => {
      const { width, height, top, left, right } = el.getBoundingClientRect()
      const { fontFamily, fontSize, fontWeight, lineHeight, alignItems } = getComputedStyle(el)
      return {
        width,
        height,
        top,
        left,
        right,
        fontFamily,
        fontSize,
        fontWeight,
        lineHeight,
        alignItems,
      }
    })
  const a = await metrics(first)
  const b = await metrics(second)
  for (const action of [a, b]) {
    assert.deepEqual(
      [
        action.width,
        action.height,
        action.fontSize,
        action.lineHeight,
        action.fontWeight,
        action.alignItems,
      ],
      [
        Array.isArray(width) ? width[action === a ? 0 : 1] : width,
        height,
        '14px',
        '20px',
        '600',
        'center',
      ],
    )
  }
  assert.equal(a.fontFamily, b.fontFamily)
  assert.equal(a.top, b.top)
  assert.equal(b.left - a.right, gap)
}

test('the account dock stays clear as servers scroll and Channels resizes', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  await page.addInitScript(connectRoom, { roomName, extraServers: 29 })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const gear = await openDock(page)
  const rail = page.getByRole('navigation', { name: 'Servers' })
  const dock = page.getByRole('region', { name: 'Account controls' })
  const add = rail.getByRole('button', { name: 'Add server' })
  for (const viewport of [
    { width: 760, height: 600 },
    { width: 1440, height: 900 },
  ]) {
    await page.setViewportSize(viewport)
    await rail.getByRole('button', { name: 'Night Shift', exact: true }).focus()
    await assertReachable(gear)
    await assertReachable(dock.getByRole('button', { name: /^Open profile/ }))
    const top = (await dock.boundingBox()).y
    await add.focus()
    await assertReachable(add)
    const bounds = await add.boundingBox()
    assert.ok(top > bounds.y + bounds.height, 'Servers scroll clear of the dock')
    assert.equal((await dock.boundingBox()).y, top)
    assert.equal(await page.getByRole('button', { name: /^Open profile/ }).count(), 1)
    for (const name of ['Help', 'App updates', 'Notification settings', 'Personal settings'])
      assert.equal(await rail.getByRole('button', { name }).count(), 0)
  }
})

test('mute and deafen reach the native join command and follow room switches', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    startInVoice: false,
    extraRooms: [{ id: 'backstage', name: 'Backstage' }],
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const button = (name, scope = page) => scope.getByRole('button', { name, exact: true })
  const dock = page.getByRole('region', { name: 'Voice controls' })
  await openDock(page)
  await button('Mute').click()
  await button('Deafen').click()
  await button('Open Green Room chat').click()
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
  await button('Join voice').click()
  await button('Undeafen', dock).waitFor()
  assert.deepEqual(await page.evaluate(() => window.rejoinRequest), {
    serverId: 'night',
    channelId: 'voice',
    startMuted: true,
    startDeafened: true,
  })
  await button('Undeafen', dock).click()
  await button('Deafen', dock).waitFor()
  await page.setViewportSize({ width: 1440, height: 900 })
  await button('Open Backstage chat').dblclick()
  await button('Return to Backstage', dock).waitFor()
  assert.deepEqual(await page.evaluate(() => window.rejoinRequest), {
    serverId: 'night',
    channelId: 'backstage',
    startMuted: true,
    startDeafened: false,
  })
  await assertReachable(button('Unmute', dock))
})

async function openAudioSettings(page) {
  await page.getByRole('button', { name: 'More voice actions' }).click()
  await page.getByRole('menuitem', { name: 'Audio settings' }).click()
}

test('Pinned messages in the narrowest window', async (t) => {
  const page = await browser.newPage({ viewport: { width: 380, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkPins(
    page,
    'http://127.0.0.1:' + server.httpServer.address().port,
    member,
    openGeneral,
    assertReachable,
  )
})
test('Pinned messages without permission, empty and failed', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkPinStates(
    page,
    'http://127.0.0.1:' + server.httpServer.address().port,
    member,
    openGeneral,
  )
})

async function openGeneral(page) {
  const button = (name) => page.getByRole('button', { name, exact: true })
  await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
  await openChannels(page)
  await button('Open text channel general').press('Enter')
  await page.getByRole('heading', { name: 'general', exact: true }).waitFor()
}

for (const [label, check] of [
  ['Display follows system changes, scales the window and survives reload', checkDisplay],
  [
    'Light theme covers the reaction toast, Who reacted and both remove dialogs',
    checkLightSurfaces,
  ],
]) {
  test(label, async (t) => {
    const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await check(
      page,
      `http://127.0.0.1:${server.httpServer.address().port}`,
      openGeneral,
      withCustomEmoji,
      withReactions,
    )
  })
}

test('Channels stay beside the conversation and fill the narrowest window', async (t) => {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkSmallWindows(page, `http://127.0.0.1:${server.httpServer.address().port}`, connectRoom)
})

test('Set up key leaves the room name readable in the narrowest window', async (t) => {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkNarrowKeyReminder(
    page,
    `http://127.0.0.1:${server.httpServer.address().port}`,
    connectRoom,
  )
})

test('header buttons keep their gap at every window width', async (t) => {
  const page = await browser.newPage()
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkHeaderGaps(page, `http://127.0.0.1:${server.httpServer.address().port}`, connectRoom)
})

test('Panel edges show their handle on hover and leave the scrollbar free', async (t) => {
  const visible = await chromium.launch({ ignoreDefaultArgs: ['--hide-scrollbars'] })
  t.after(() => visible.close())
  const page = await visible.newPage({ viewport: { width: 1440, height: 900 } })
  page.setDefaultTimeout(5000)
  await checkPanelEdges(page, `http://127.0.0.1:${server.httpServer.address().port}`)
})

test('Sound switches save independently of previews, desktop alerts and channel levels', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (message) => {
    if (['error', 'warning'].includes(message.type())) errors.push(message.text())
  })
  await page.addInitScript(connectRoom, { roomName: 'Green Room' })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const toggle = (name) => page.getByRole('switch', { name, exact: true })
  await (await openDock(page)).click()
  const panel = page.getByRole('region', { name: 'Sounds' })
  assert.equal(await panel.getByRole('switch').count(), 13)
  const dm = toggle('Direct messages')
  const listen = button('Preview Direct messages')
  const save = button('Save changes')
  await toggle('Desktop notifications').check()
  await page.getByRole('combobox', { name: 'Notifications for Green Room' }).selectOption('all')
  await dm.press('Space')
  assert.ok(!(await dm.isChecked()))
  await page.keyboard.press('Shift+Tab')
  assert.ok(await listen.evaluate((el) => el.matches(':focus-visible')))
  await page.evaluate(() => {
    window.holdPreview = true
  })
  await page.keyboard.press('Enter')
  const width = () =>
    page.locator('#sound-directMessage').evaluate((el) => el.previousElementSibling.offsetWidth)
  const stop = button('Stop Direct messages')
  await stop.waitFor()
  const playing = await width()
  assert.ok(await stop.evaluate((el) => el === document.activeElement))
  assert.equal(await page.evaluate(() => window.previewedSound), 'directMessage')
  assert.equal(await page.evaluate(() => window.savedNotifications), undefined)
  await page.keyboard.press('Enter')
  await listen.waitFor()
  assert.equal(await width(), playing)
  await page.evaluate(() => {
    window.holdPreview = false
  })
  assert.ok(await listen.evaluate((el) => el === document.activeElement))
  await save.click()
  await page.getByText('Changes saved').waitFor()
  const prefs = await page.evaluate(() => window.savedNotifications)
  assert.deepEqual(prefs.disabledSounds, ['directMessage'])
  assert.equal(prefs.desktop, true)
  assert.deepEqual(Object.values(prefs.channels), ['all'])
  await button('Display').click()
  await page.getByRole('radio', { name: 'Light', exact: true }).check()
  await button('Notifications').click()
  await page.waitForFunction(
    () => document.querySelector('#sound-directMessage')?.checked === false,
  )
  assert.ok(await save.isDisabled())
  await toggle('Do not disturb').check()
  for (const viewport of [
    { width: 1440, height: 900 },
    { width: 608, height: 480 },
  ]) {
    await page.setViewportSize(viewport)
    await save.focus()
    await toggle('Connection restored').focus()
    await assertReachable(toggle('Connection restored'))
    await assertReachable(save)
    assert.ok(
      await page.locator('.notification-body').evaluate((el) => el.scrollWidth <= el.clientWidth),
    )
  }
  assert.ok(await listen.isDisabled())
  assert.ok(await dm.isEnabled())
  // A pack with a long name, on the narrowest window.
  await page.setViewportSize({ width: 380, height: 600 })
  const name = 'LongUnbrokenPackName'.repeat(2)
  await page.evaluate((name) => {
    window.nextSoundPack = { id: 'long', name, author: 'Mina', sounds: ['join'] }
  }, name)
  await button('Install a sound pack').press('Enter')
  const pack = page.getByRole('radio', { name: new RegExp('^' + name) })
  await pack.waitFor()
  assert.ok(await pack.isChecked())
  await button('Remove ' + name).press('Enter')
  await assertReachable(button('Keep'))
  await assertReachable(button('Remove'))
  assert.ok(
    await page.locator('.notification-body').evaluate((el) => el.scrollWidth <= el.clientWidth),
  )
  await button('Remove').press('Enter')
  await page.getByText(name + ' is removed.').waitFor()
  const install = button('Install a sound pack')
  assert.ok(await install.evaluate((el) => el === document.activeElement))
  assert.deepEqual(errors, [])
})

test('A sound pack is made from files, down to a small window', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1100, height: 820 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.addInitScript(connectRoom, { roomName, startInVoice: false })
  await page.addInitScript(() => {
    window.soundLengths = { 'friday-stream.mp3': 21600, 'fanfare.mp3': 14.2 }
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await (await openDock(page)).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const button = (name) => settings.getByRole('button', { name, exact: true })
  await button('Notifications').click()
  await button('Make your own').click()
  const title = settings.getByRole('heading', { name: 'Make a sound pack', exact: true })
  await title.waitFor()
  assert.ok(await title.evaluate((el) => el === document.activeElement))

  const files = settings.getByLabel('Audio files')
  const audio = (name) => ({ name, mimeType: 'audio/mpeg', buffer: Buffer.from('sound') })
  await files.setInputFiles([audio('kicked.mp3'), audio('airhorn.mp3'), audio('old.wma')])
  await settings.getByText('2 files need a look').waitFor()
  assert.equal((await page.evaluate(() => window.soundPiece)).size, 4)
  await button('Dismiss old.wma').click()
  await settings.getByLabel('Use airhorn.mp3 for').selectOption({ label: 'Mentions' })
  await settings.getByText('airhorn.mp3 · 0.8 s').waitFor()

  // Drag the end of the box, then the box itself.
  await button('Choose a file for Joined voice').click()
  await files.setInputFiles([audio('fanfare.mp3')])
  const wave = settings.locator('.wave').last()
  await wave.scrollIntoViewIfNeeded()
  const box = await wave.boundingBox()
  const drag = async (from, to) => {
    const at = (time) => box.x + (time / 14.2) * box.width
    await page.mouse.move(at(from), box.y + box.height / 2)
    await page.mouse.down()
    await page.mouse.move(at(to), box.y + box.height / 2, { steps: 4 })
    await page.mouse.up()
  }
  const near = async (start, end) => {
    await page.waitForFunction(
      ([start, end]) =>
        window.cutSound.cue === 'join' &&
        Math.abs(window.cutSound.start - start) < 0.15 &&
        Math.abs(window.cutSound.end - end) < 0.15,
      [start, end],
    )
  }
  await near(0, 5)
  await drag(5, 3)
  await near(0, 3)
  await drag(1.5, 7.5)
  await near(6, 9)

  // A file of hours has a close-up, also in the smallest window.
  await button('Choose a file for Left voice').click()
  await files.setInputFiles([audio('friday-stream.mp3')])
  await button('Edit Left voice').click()
  await page.setViewportSize({ width: 380, height: 600 })
  await settings.getByText('Close-up, 20 seconds').waitFor()
  await settings.getByLabel('Start', { exact: true }).fill('2:23:07.6')
  await page.keyboard.press('Enter')
  await page.waitForFunction(() => Math.abs(window.cutSound.start - 8587.6) < 0.01)
  await button('Listen').scrollIntoViewIfNeeded()
  await assertReachable(button('Listen'))
  await button('Done').scrollIntoViewIfNeeded()
  await assertReachable(button('Done'))
  await assertReachable(button('Save and use'))
  assert.ok(
    await page
      .locator('.sound-maker')
      .evaluate((el) =>
        [...el.querySelectorAll('.notification-body, fieldset, footer')].every(
          (part) =>
            part.scrollWidth <= part.clientWidth &&
            part.getBoundingClientRect().right <=
              el.closest('.settings-content').getBoundingClientRect().right,
        ),
      ),
  )

  await settings.getByLabel('Name', { exact: true }).fill('Basement Radio')
  // The button to stop is as wide as the one to listen, at every size.
  const same = async (listen, stop) => {
    const { width } = await button(listen).boundingBox()
    await button(listen).click()
    assert.equal((await button(stop).boundingBox()).width, width)
    await button(stop).click()
    await button(listen).waitFor()
  }
  await page.evaluate(() => {
    window.holdPreview = true
  })
  for (const width of [380, 1100]) {
    await page.setViewportSize({ width, height: 600 })
    await same('Preview Mentions', 'Stop Mentions')
    await same('Listen', 'Stop')
  }
  await button('Share as file').click()
  await settings.getByText('Saved. Send the file to anyone.').waitFor()
  await button('Save and use').click()
  await settings.getByText('Basement Radio is saved and in use.').waitFor()
  assert.ok(await settings.getByRole('radio', { name: /^Basement Radio/ }).isChecked())
  await page.waitForFunction(() => document.activeElement?.id === 'make-sound-pack')
  await button('Change Basement Radio').waitFor()
  assert.deepEqual(errors, [])
})

async function startReply(t, options = roomName, viewport = { width: 760, height: 600 }) {
  const page = await browser.newPage({ viewport })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, options)
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await openGeneral(page)
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })
  const dock = page.getByRole('region', { name: 'Voice controls' })
  await dock.getByText(roomName, { exact: true }).waitFor()
  const message = page.getByRole('listitem').filter({ hasText: 'Who can bring a recorder?' })
  await message.hover()
  await button('Reply', message).click()
  const target = page.getByText('Replying to Mina', { exact: true })
  await target.waitFor()
  const input = page.getByRole('textbox', { name: 'Message', exact: true })
  const [first, second] = draft.split('\n')
  await input.fill(first)
  await input.press('Shift+Enter')
  await page.keyboard.insertText(second)
  assert.equal(await input.inputValue(), draft)
  const send = button('Send')
  const leave = button('Leave voice', dock)
  await assertReachable(send)
  await assertReachable(leave)
  return { page, dock, input, target, send, leave, audio: button('More voice actions', dock) }
}

test('a long unbroken room name keeps the call bar and composer inside a compact window', async (t) => {
  const page = await browser.newPage({ viewport: { width: 608, height: 480 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const name = 'W'.repeat(64)
  await page.addInitScript(connectRoom, { roomName: name })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await openGeneral(page)
  await page.getByRole('textbox', { name: 'Message', exact: true }).fill(draft)
  await page.evaluate(() => document.fonts.ready)
  for (const width of [608, 760]) {
    await page.setViewportSize({ width, height: width === 608 ? 480 : 600 })
    const room = page.getByRole('button', { name: 'Return to ' + name, exact: true })
    await assertReachable(page.getByRole('button', { name: 'Send', exact: true }))
    await assertReachable(page.getByRole('button', { name: 'Leave voice', exact: true }))
    await room.focus()
    await page.getByRole('tooltip', { name }).waitFor()
    await page.keyboard.press('Escape')
    await page.getByRole('tooltip').waitFor({ state: 'hidden' })
    await room.blur()
  }
})

test('an invitation leaves the call and unsent reply intact', async (t) => {
  const { page, input, leave, target } = await startReply(t)
  await page.evaluate(() =>
    window.openAppLink('sideband://join?address=games.example#p.Qj5aBXoMRZ0rjx2-D4_Gww'),
  )
  await page.getByText('Invitation code included').waitFor()
  await page.keyboard.press('Escape')
  await page.getByText('Invitation code included').waitFor({ state: 'hidden' })
  await assertReachable(leave)
  assert.ok(await target.isVisible())
  assert.equal(await input.inputValue(), draft)
  assert.equal(await page.evaluate(() => window.probeRequest), undefined)
})

test('a search result opens the room conversation at its message without joining audio', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    roomId: '01J123456789ABCDEFGHJKMNPQ',
    roomChat: true,
    startInVoice: false,
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await button('Search messages').click()
  await page.getByLabel('Search words').fill('soundcheck')
  await button('Search filters').click()
  await page
    .getByRole('combobox', { name: 'Channel' })
    .selectOption({ label: 'Voice · Green Room' })
  await button('Search').click()
  await button('Jump to message by Mina').click()
  await page.waitForFunction(
    () => document.activeElement?.getAttribute('data-message-id') === '01J123456789ABCDEFGHJKMNPR',
  )
  await assertReachable(button('Join voice'))
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
})

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`publishing Welcome at ${viewport.width} × ${viewport.height}`, async (t) => {
    await checkWelcomePage(
      t,
      browser,
      viewport,
      `http://127.0.0.1:${server.httpServer.address().port}`,
    )
  })

  test(`live settings preserve focus, scroll and independent drafts at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      startInVoice: false,
      permissions: { canManageServer: true, supportsReactions: true },
    })
    await page.addInitScript(liveSettings)
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await (await openDock(page)).click()
    await button('Server administration').click()
    await chooseTool(page, 'Server settings')
    const dialog = page.getByRole('dialog', { name: 'Server settings', exact: true })
    const field = (name) => dialog.getByRole('textbox', { name, exact: true })
    const name = field('Server name')
    const emoji = field('Different emoji per message')
    const limit = field('Reactions per member')
    const scroll = () => dialog.locator('.server-settings').evaluate((el) => el.scrollTop)
    const focused = (input) => input.evaluate((el) => document.activeElement === el)
    await name.focus()
    await emoji.waitFor()
    await page.evaluate(() => window.changeSettings({ name: 'Friday Games' }))
    await page.waitForFunction(
      () => document.querySelector('.server-settings input')?.value === 'Friday Games',
    )
    assert.ok(await focused(name))
    await name.fill('My local draft')
    await emoji.click()
    await dialog.locator('.server-settings').evaluate((el) => {
      el.scrollTop = el.scrollHeight
    })
    const position = await scroll()
    assert.ok(position > 0)
    await page.evaluate(() => window.changeLimits({ perMember: 6 }))
    await page.waitForFunction(
      () => document.getElementById('reaction-limit-perMember')?.value === '6',
    )
    assert.ok(await focused(emoji))
    assert.equal(await scroll(), position)
    await emoji.fill('40')
    await page.evaluate(() => {
      window.changeLimits({ emojiPerMessage: 24 }, 'Owen')
      window.changeLimits({ perMember: 4 }, 'Mina')
    })
    const review = button('Review changes')
    const apply = button('Apply choices')
    await review.waitFor()
    assert.equal(await emoji.inputValue(), '40')
    assert.ok(await button('Save reaction limits').isDisabled())
    await review.click()
    const limitsDialog = page.getByRole('dialog', { name: 'Review reaction limits' })
    await limitsDialog.waitFor()
    await limitsDialog.getByText(/@owen/).waitFor()
    await limitsDialog.getByText(/@mina/).waitFor()
    assert.ok(await apply.isDisabled())
    assert.ok(await limitsDialog.getByRole('radio', { name: /Server · 4$/ }).isChecked())
    await page.keyboard.press('Escape')
    assert.equal(await emoji.inputValue(), '40')
    await review.click()
    await limitsDialog.getByRole('radio', { name: /Mine.*40/ }).check()
    await assertReachable(apply)
    await apply.click()
    assert.equal(await emoji.inputValue(), '40')
    assert.equal(await limit.inputValue(), '4')
    assert.equal(await name.inputValue(), 'My local draft')
    assert.ok(await button('Save reaction limits').isEnabled())
    await page.evaluate(() => window.changeSettings({ name: 'Friday Soundcheck' }))
    await review.waitFor()
    assert.ok(await button('Save settings').isDisabled())
    await review.click()
    const settingsDialog = page.getByRole('dialog', { name: 'Review server settings' })
    await settingsDialog.getByRole('radio', { name: /Server.*Friday Soundcheck/ }).check()
    await apply.click()
    assert.equal(await name.inputValue(), 'Friday Soundcheck')
    assert.equal(await emoji.inputValue(), '40')
    await button('Save reaction limits').click()
    await dialog.getByText('Reaction limits saved.', { exact: true }).waitFor()
  })

  test(`three shares follow focus, manual sound and size at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkGroup(page, 'http://127.0.0.1:' + server.httpServer.address().port, member)
  })

  test(`room player, mini player and fullscreen at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await checkViewer(page, 'http://127.0.0.1:' + server.httpServer.address().port, member)
  })

  test(`closing a shared window clears fullscreen and keeps voice at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await setupViewer(page, member, 1)
    await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await button('Members').waitFor()
    await openChannels(page)
    await button('Watch Mina’s screen').click()
    await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
    await button('Fullscreen Mina’s screen').click()
    await button('Exit fullscreen').waitFor()
    await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
    // The track can disappear before the native playback worker exits.
    await page.evaluate(() => {
      window.video.tracks = []
    })
    await page.getByText('Mina stopped sharing.').waitFor()
    assert.equal(await page.evaluate(() => window.placement['viewer-7'].bounds), null)
    assert.deepEqual(await page.evaluate(() => window.actions), ['fullscreen', 'exitFullscreen'])
    await page.locator('.viewer-notice').getByRole('button', { name: 'Close' }).click()
    await page.evaluate(() => {
      window.video.watching = []
    })
    await button('People in voice').waitFor()
    assert.equal(await page.locator('[data-picture]').count(), 0)
    assert.ok(await button('Leave voice').first().isVisible())
  })

  test(`watch a screen from Channels and Members at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    const longName = 'Owen with a very long display name'
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      members: [member('jules', 'Jules'), member('mina', 'Mina', true), member('owen', longName)],
      extraRooms: [{ id: 'other', name: 'Backstage' }],
      occupants: [
        { userId: 'mina', channelId: 'voice' },
        { userId: 'owen', channelId: 'other', muted: true, deafened: true, serverMuted: true },
      ],
    })
    await page.addInitScript(() => {
      const invoke = window.__TAURI_INTERNALS__.invoke
      window.viewerCalls = []
      window.shares = {
        canShare: true,
        share: null,
        tracks: [
          { track: 7, user: 'mina', channel: 'voice' },
          { track: 8, user: 'owen', channel: 'other' },
          { track: 9, user: 'jules', channel: 'voice' },
        ],
        watching: [],
      }
      window.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'screen_snapshot') return structuredClone(window.shares)
        if (command === 'position_viewer') return
        if (command !== 'open_stream_viewer') return invoke(command, args)
        window.viewerCalls.push(args)
        if (!window.shares.watching.some((v) => v.track === args.trackId)) {
          await new Promise((resolve) => {
            window.viewerReady = resolve
          })
          window.shares.watching.push({
            track: args.trackId,
            label: 'viewer-7',
            popped: false,
            state: 'playing',
          })
        }
        return window.shares.watching[0]
      }
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const tree = page.locator('#channel-tree')
    const panel = page.getByRole('complementary', { name: 'Members', exact: true })
    const button = (root, name) => root.getByRole('button', { name, exact: true })
    const watch = (root) => button(root, 'Watch Mina’s screen')
    const watching = (root) => button(root, 'Watching Mina’s screen. Bring viewer forward')
    async function checkRows(root) {
      const outside = button(root, `Join to watch ${longName}’s screen`)
      await outside.waitFor()
      assert.ok(await outside.isDisabled())
      assert.match(await outside.innerText(), /LIVE/)
      assert.equal(await root.locator('.stream-live').count(), 3)
      assert.equal(await root.locator('.stream-watch').count(), 2)
      for (const row of await root.locator('.has-share').all()) {
        assert.ok(
          await row.evaluate((el) => {
            const bounds = el.getBoundingClientRect()
            const name = el.querySelector('.member-names strong')
            if (name.scrollHeight > name.clientHeight) return false
            return [
              ...el.querySelectorAll('.stream-watch, .stream-live, .member-names strong'),
            ].every((part) => {
              const rect = part.getBoundingClientRect()
              return (
                rect.left >= bounds.left &&
                rect.right <= bounds.right &&
                rect.top >= bounds.top &&
                rect.bottom <= bounds.bottom &&
                rect.width > 0
              )
            })
          }),
          await row.innerText(),
        )
      }
    }
    await openChannels(page)
    await checkRows(tree)
    await assertReachable(watch(tree))
    await watch(tree).getByText('LIVE').click()
    const opening = tree.getByRole('button', { name: /^Opening/ })
    assert.equal(await opening.getAttribute('aria-busy'), 'true')
    await opening.press('Enter')
    if (viewport.width === 760) await opening.press('Escape')
    await button(page, 'Members').click()
    await checkRows(panel)
    assert.equal(
      await panel.getByRole('button', { name: /^Opening/ }).getAttribute('aria-busy'),
      'true',
    )
    await page.evaluate(() => window.viewerReady())
    await page.getByRole('heading', { name: 'Green Room', exact: true }).waitFor()
    await page.getByRole('img', { name: 'Mina’s screen' }).waitFor()
    if (!(await panel.isVisible())) await button(page, 'Members').click()
    await assertReachable(watching(panel))
    await watching(panel).press('Enter')
    const call = { serverId: 'night', trackId: 7 }
    assert.deepEqual(await page.evaluate(() => window.viewerCalls), [call, call])
    await page.evaluate(() => {
      window.shares.watching = []
    })
    if (!(await panel.isVisible())) await button(page, 'Members').click()
    await watch(panel).waitFor()
    await page.evaluate(() => {
      window.shares.tracks = []
    })
    await panel.locator('.stream-live').first().waitFor({ state: 'detached' })
    assert.equal(await tree.locator('.stream-watch').count(), 0)
    assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
  })

  test(`Welcome keeps reading, joining and switching independent at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    const errors = []
    page.on('pageerror', (e) => errors.push(e.message))
    page.on('console', (msg) => {
      if (['error', 'warning'].includes(msg.type())) errors.push(msg.text())
    })
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      startInVoice: false,
      extraRooms: [{ id: 'backstage', name: 'Backstage' }],
      members: [member('mina', 'Mina'), member('owen', 'Owen'), member('jules', 'Jules')],
      occupants: [
        { userId: 'mina', channelId: 'voice' },
        { userId: 'owen', channelId: 'voice' },
      ],
    })
    await page.addInitScript(() => {
      localStorage.setItem(
        'sideband.conversation.night/jules',
        JSON.stringify({ id: 'general', kind: 'channel' }),
      )
    })
    const url = `http://127.0.0.1:${server.httpServer.address().port}/`
    await page.goto(url)
    const button = (name) => page.getByRole('button', { name, exact: true })
    const heading = (name) => page.getByRole('heading', { name, exact: true })
    const checkChannels = async (room) => {
      await openChannels(page)
      await button('Show ' + room).waitFor()
      const tree = page.getByRole('complementary', { name: 'Channel tree' })
      assert.doesNotMatch(await tree.ariaSnapshot(), /switching rooms|disconnects? you from/i)
    }
    const shot = async (name) => {
      if (process.env.WELCOME_SHOT) {
        await page.evaluate(() => document.fonts.ready)
        await page.screenshot({ path: `${process.env.WELCOME_SHOT}-${name}-${viewport.width}.png` })
      }
    }
    await heading('Welcome to Night Shift').waitFor()
    assert.equal(page.url(), url)
    assert.equal(await page.title(), 'Sideband')
    assert.equal(await page.getByRole('textbox', { name: 'Message' }).count(), 0)
    assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
    await shot('welcome')
    await openChannels(page)
    await assertReachable(button('Open Green Room chat'))
    await button('Open Green Room chat').focus()
    if (viewport.width === 760) await shot('drawer')
    assert.ok(await button('Open Green Room chat').evaluate((el) => document.activeElement === el))
    await page.keyboard.press('Space')
    await heading('Green Room').waitFor()
    assert.ok(await heading('Green Room').evaluate((el) => document.activeElement === el))
    await page.getByText('Ready for soundcheck?').waitFor()
    await shot('before')
    await page.keyboard.press('Tab')
    assert.ok(await button('Jump to message box').evaluate((el) => el === document.activeElement))
    await page.keyboard.press('Enter')
    assert.ok(
      await page
        .getByRole('textbox', { name: 'Message', exact: true })
        .evaluate((el) => el === document.activeElement),
    )
    assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
    if (viewport.width === 760) await button('Join voice').press('Enter')
    else await button('Open Green Room chat').dblclick()
    const dock = page.getByRole('region', { name: 'Voice controls' })
    await dock.getByText('Green Room', { exact: true }).waitFor()
    await heading('Green Room').waitFor()
    await shot('joined')
    await checkChannels('Green Room')
    await shot('active-channels')
    await button('Open Backstage chat').click()
    await heading('Backstage').waitFor()
    assert.equal(await page.getByText(/disconnects? you from/).count(), 0)
    await dock.getByText('Green Room', { exact: true }).waitFor()
    await shot('switch')
    await checkChannels('Green Room')
    await shot('browsing-channels')
    if (viewport.width === 760) await page.keyboard.press('Escape')
    await button('Switch voice to Backstage').click()
    await dock.getByText('Backstage', { exact: true }).waitFor()
    await checkChannels('Backstage')
    await shot('switched-channels')
    await button('Welcome').click()
    await heading('Welcome to Night Shift').waitFor()
    await dock.getByText('Backstage', { exact: true }).waitFor()
    assert.equal(await button('Check your headset').count(), 0)
    await button('Leave voice').click()
    await dock.waitFor({ state: 'detached' })
    await heading('Welcome').waitFor()
    await page.keyboard.press('Control+Shift+ArrowUp')
    await heading('Backstage').waitFor()
    await page.keyboard.press('Control+Shift+ArrowDown')
    await heading('general').waitFor()
    assert.equal(await dock.count(), 0)
    await page.reload()
    await heading('Welcome to Night Shift').waitFor()
    assert.equal(await page.getByRole('textbox', { name: 'Message' }).count(), 0)
    assert.equal(await page.locator('vite-error-overlay').count(), 0)
    assert.deepEqual(errors, [])
  })

  for (const startInVoice of [false, true]) {
    test(`room chat preserves audio (in call: ${startInVoice}) at ${viewport.width} × ${viewport.height}`, async (t) => {
      const page = await browser.newPage({ viewport })
      t.after(() => page.close())
      page.setDefaultTimeout(5000)
      await page.addInitScript(connectRoom, {
        roomName: 'Green Room',
        roomChat: true,
        startInVoice,
      })
      await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
      const button = (name) => page.getByRole('button', { name, exact: true })
      const dock = page.getByRole('region', { name: 'Voice controls' })
      const input = page.getByRole('textbox', { name: 'Message', exact: true })
      const tree = async () => {
        await openChannels(page)
      }
      await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
      await assertReachable(button('Search messages'))
      await assertReachable(button('Members'))
      await tree()
      await assertReachable(page.locator('.dock-settings'))
      const open = button(startInVoice ? 'Show Green Room' : 'Open Green Room chat')
      await assertReachable(open)
      await open.press('Enter')
      await page.getByText('Ready for soundcheck?', { exact: true }).waitFor()
      assert.equal(await page.getByText('Who can bring a recorder?').count(), 0)
      await input.fill('I’ll bring the field recorder.')
      if (startInVoice) {
        // The icon shows on hover only, and leads from the people back to chat.
        const people = page.getByRole('list', { name: 'People in voice' })
        assert.equal(await people.count(), 0)
        await button('People in voice').click()
        await people.waitFor()
        assert.equal(await button('Close room chat').count(), 0)
        await tree()
        const icon = button('Read Green Room chat')
        const opacity = () => icon.evaluate((el) => getComputedStyle(el).opacity)
        await page.mouse.move(viewport.width - 5, 5)
        assert.equal(await opacity(), '0')
        await open.hover({ position: { x: 20, y: 10 } })
        assert.equal(await opacity(), '1')
        await icon.click()
        await people.waitFor({ state: 'detached' })
        assert.equal(await input.inputValue(), 'I’ll bring the field recorder.')
      }
      if (!startInVoice) await assertReachable(button('Join voice'))
      await tree()
      await button('Welcome').press('Enter')
      await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
      await tree()
      await open.click()
      assert.equal(await input.inputValue(), 'I’ll bring the field recorder.')
      await assertReachable(button('Send'))
      await button('Send').click()
      await page
        .getByRole('listitem')
        .filter({ hasText: 'I’ll bring the field recorder.' })
        .waitFor()
      const calls = await page.evaluate(() => window.compactCall)
      assert.deepEqual(
        calls.messagesSent.map((m) => m.channelId),
        ['voice'],
      )
      assert.equal(calls.leaves, 0)
      assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
      assert.equal(await dock.isVisible(), startInVoice)
      if (startInVoice) await assertReachable(dock.getByRole('button', { name: 'Leave voice' }))
      else {
        await page.evaluate(() => window.setRoomAccess('voice', false))
        await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
        assert.equal(await page.getByText('Ready for soundcheck?').count(), 0)
      }
    })
  }

  test(`reply drafts survive room chat and require explicit conversion at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, startInVoice: false })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await openGeneral(page)
    const button = (name) => page.getByRole('button', { name, exact: true })
    const navigate = async (name) => {
      await openChannels(page)
      await button(name).click()
    }
    const input = page.getByRole('textbox', { name: 'Message', exact: true })
    const sent = () => page.evaluate(() => window.compactCall.messagesSent)
    for (const [index, state] of ['visible', 'off-page', 'deleted', 'missing'].entries()) {
      await page.evaluate(() => window.setReplyOriginal('visible'))
      const row = page
        .getByRole('listitem')
        .filter({ hasText: 'Who can bring a recorder?' })
        .first()
      await row.hover()
      await row.getByRole('button', { name: 'Reply', exact: true }).click()
      await input.fill(draft)
      await navigate(`Open ${roomName} chat`)
      await button('Join voice').waitFor()
      await page.evaluate((value) => window.setReplyOriginal(value), state)
      await navigate('Open text channel general')
      await input.waitFor()
      assert.equal(await input.inputValue(), draft)
      const missing = state === 'deleted' || state === 'missing'
      if (missing) {
        await page.getByText('The original message is unavailable.', { exact: true }).waitFor()
        assert.ok(await button('Send').isDisabled())
        await input.press('Escape')
        await input.press('Enter')
        assert.equal((await sent()).length, index)
        const convert = button('Continue as new message')
        await assertReachable(convert)
        await convert.focus()
        await page.keyboard.press('Enter')
        assert.ok(await input.evaluate((el) => el === document.activeElement))
        assert.equal(await input.inputValue(), draft)
        assert.equal((await sent()).length, index)
      } else {
        await page.getByText('Replying to Mina', { exact: true }).waitFor()
      }
      await assertReachable(button('Send'))
      await button('Send').click()
      await page.waitForFunction(
        (count) => window.compactCall.messagesSent.length === count,
        index + 1,
      )
      const posted = (await sent()).at(-1)
      assert.equal(posted.content, draft)
      assert.equal(posted.replyTo, missing ? null : '01')
      await page.waitForFunction(() => document.querySelector('textarea')?.value === '')
      assert.equal(await button('Cancel reply').count(), 0)
      assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
    }
  })
}

test('room alerts leave a native picture in place at 125% and moving over it reveals controls', async (t) => {
  const page = await browser.newPage({
    viewport: { width: 608, height: 480 },
    reducedMotion: 'reduce',
  })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await setupViewer(page, member)
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  const click = async (name) => page.getByRole('button', { name, exact: true }).first().click()
  await openChannels(page)
  await click('Watch Mina’s screen')
  await page.waitForFunction(() => window.placement['viewer-7']?.bounds)
  const before = await page.evaluate(() => window.placement['viewer-7'].bounds)
  await page.evaluate(() => window.previewRoomMessage('Who is ready?'))
  await page.getByText('Who is ready?').waitFor()
  await assertReachable(page.getByRole('button', { name: 'Room chat', exact: true }))
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  )
  assert.deepEqual(await page.evaluate(() => window.placement['viewer-7'].bounds), before)
  await page.mouse.move(1, 1)
  const leave = page.getByRole('button', { name: 'Leave voice' })
  await assertReachable(leave)
  await page.evaluate(() => window.pictureActivity())
  await assertReachable(leave)
})

test('a room keeps the draft and reading position across panels and browsing', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    roomChat: true,
    startInVoice: true,
  })
  await page.addInitScript(() => {
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      const result = await invoke(command, args)
      if (command === 'chat_snapshot' && args.channelId === 'voice') {
        const [example] = result.messages
        result.messages = Array.from({ length: 65 }, (_, i) => ({
          ...example,
          id: String(100 + i),
          content: 'Soundcheck ' + i + ' — the next take is ready.',
          createdAt: example.createdAt + i * 600000,
        }))
      }
      return result
    }
  })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const input = page.getByRole('textbox', { name: 'Message', exact: true })
  await button('Show Green Room').click()
  await input.fill('Keep my place')
  const list = page.locator('.chat-scroll')
  await list.getByText(/^Soundcheck 64 /).waitFor()
  await list.evaluate((el) => {
    el.scrollTop = el.scrollHeight / 2
  })
  const firstVisible = () =>
    list.evaluate((el) => {
      const { top } = el.getBoundingClientRect()
      const row = [...el.querySelectorAll('[data-message-id]')].find(
        (item) => item.getBoundingClientRect().bottom > top + 2,
      )
      return row?.getAttribute('data-message-id')
    })
  await list.getByText(/^Soundcheck 32 /).waitFor()
  await page.evaluate(() => document.fonts.ready)
  const anchor = await firstVisible()
  assert.ok(anchor)
  await button('People in voice').click()
  await input.waitFor({ state: 'detached' })
  await button('Resume draft').click()
  await list.locator('[data-message-id="' + anchor + '"]').waitFor()
  await button('Members').click()
  await button('Resume draft').click()
  await list.locator('[data-message-id="' + anchor + '"]').waitFor()
  assert.equal(await input.inputValue(), 'Keep my place')
  assert.equal(await firstVisible(), anchor)
  await button('Open text channel general').click()
  await button('Show Green Room').click()
  await list.locator('[data-message-id="' + anchor + '"]').waitFor()
  assert.equal(await input.inputValue(), 'Keep my place')
  assert.equal(await firstVisible(), anchor)
  await button('Close room chat').click()
  await button('Open text channel general').click()
  await button('Show Green Room').click()
  assert.equal(await input.count(), 0)
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
})

test('the message box keeps focus and typed text while a message sends', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, { roomName, startInVoice: false, sendDelay: 600 })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page.getByRole('button', { name: 'Open text channel general', exact: true }).click()
  const input = page.getByRole('textbox', { name: 'Message', exact: true })
  await input.fill('first')
  await input.press('Enter')
  await page.getByRole('button', { name: 'Sending…' }).waitFor()
  assert.ok(await input.isEnabled(), 'The message box stays enabled while sending')
  assert.ok(await input.evaluate((el) => document.activeElement === el), 'It keeps focus')
  await input.press('Enter')
  await input.press('Shift+Enter')
  await page.keyboard.insertText('second')
  await page.getByRole('button', { name: 'Send', exact: true }).waitFor()
  assert.equal(await input.inputValue(), 'second')
  assert.ok(await input.evaluate((el) => document.activeElement === el))
  const sent = await page.evaluate(() => window.compactCall.messagesSent.map((m) => m.content))
  assert.deepEqual(sent, ['first'])
})

test('connect to Welcome, read chat, and join from compact and wide Windows layouts', async (t) => {
  for (const width of [760, 900, 1024, 1440]) {
    const page = await browser.newPage({
      viewport: { width, height: 600 },
      userAgent:
        'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/142.0 Safari/537.36',
    })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName,
      startInVoice: false,
      savedProfile: true,
      httpsPort: 8443,
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page
      .getByRole('navigation', { name: 'Servers' })
      .getByRole('button', { name: 'Night Shift', exact: true })
      .click()
    const connect = page.getByRole('button', { name: 'Connect as jules' })
    await assertReachable(connect)
    assert.equal(await page.getByLabel('Password', { exact: true }).count(), 0)
    assert.equal(await page.evaluate(() => window.signInRequest), undefined)
    await connect.click()
    await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
    assert.equal(await page.getByRole('textbox', { name: 'Message' }).count(), 0)
    assert.deepEqual(await page.evaluate(() => window.signInRequest), {
      host: 'nightshift.example',
      port: 443,
      httpsPort: 8443,
      mode: 'linkedProfile',
      username: '',
      inviteCode: '',
    })
    const channels = page.getByRole('button', { name: 'Channels', exact: true })
    const general = page.getByRole('button', { name: 'Open text channel general' })
    const voice = page.getByRole('button', { name: `Open ${roomName} chat` })
    assert.equal(await channels.count(), 0, 'the list stays beside the conversation')
    await assertReachable(voice)
    await voice.click()
    const heading = page.getByRole('heading', { name: roomName, exact: true })
    await heading.waitFor()
    assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
    const join = page.getByRole('button', { name: 'Join voice', exact: true })
    await assertReachable(join)
    await join.click()
    await page
      .locator('.voice-dock')
      .getByRole('button', { name: 'Leave voice', exact: true })
      .waitFor()
    await assertReachable(general)
    await general.focus()
    await page.keyboard.press('Enter')
    await page.getByRole('heading', { name: 'general', exact: true }).waitFor()
    await assertReachable(page.getByRole('textbox', { name: 'Message', exact: true }))
    await page.close()
  }
})

for (const firstJoin of [true, false]) {
  test(`unsupported platform offers Close on ${firstJoin ? 'first launch' : 'saved server'}`, async (t) => {
    const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName,
      firstJoin,
      savedProfile: !firstJoin,
      serverName: 'Friday Games',
      serverHost: 'fridaygames.example',
      profileFailure: {
        code: 'profile_unsupported',
        message:
          'Use Sideband on macOS, Windows or Linux with a Secret Service keyring to open your profile.',
      },
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page
      .getByRole('navigation', { name: 'Servers' })
      .getByRole('button', { name: firstJoin ? 'Add server' : 'Friday Games', exact: true })
      .click()
    const options = page.getByRole('button', { name: 'Sign-in options' })
    if (!firstJoin) await options.press('Enter')
    const dialog = page.getByRole('dialog')
    const heading = dialog.getByRole('heading', { name: 'Profiles aren’t supported here' })
    await heading.waitFor()
    assert.ok(await heading.evaluate((el) => el === document.activeElement))
    assert.equal(await dialog.getByRole('button', { name: 'Try again' }).count(), 0)
    const close = dialog.locator('.join-primary')
    await assertReachable(close)
    if (process.env.PROFILE_ACCESS_SHOT)
      await page.screenshot({
        path: `${process.env.PROFILE_ACCESS_SHOT}/unsupported-${firstJoin ? 'first' : 'saved'}.png`,
      })
    assert.equal(Math.round((await close.boundingBox()).y), firstJoin ? 189 : 249)
    if (firstJoin) await close.press('Enter')
    else await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    if (!firstJoin) assert.ok(await options.evaluate((el) => el === document.activeElement))
    assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  })
}

test('first join identifies the profile and Back preserves both ports at 760 × 600', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  await page.addInitScript(connectRoom, {
    roomName,
    firstJoin: true,
    startInVoice: false,
    profileName: 'Tommy',
    registrationMode: 'invite',
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
  const dialog = page.getByRole('dialog')
  const address = dialog.getByLabel('Server address or invitation')
  const https = dialog.getByLabel('HTTPS port', { exact: false })
  await address.fill('fridaygames.example:5781')
  await dialog.getByText('Advanced connection options').click()
  await https.fill('8443')
  const find = dialog.getByRole('button', { name: 'Find server' })
  await find.click()
  const join = dialog.getByRole('button', { name: 'Join with profile' })
  const back = dialog.getByRole('button', { name: 'Back', exact: true })
  assert.ok(await join.isDisabled())
  await assertReachable(back)
  assert.equal(await dialog.locator('.profile-picture').textContent(), 'T')
  assert.ok(await dialog.getByText('Tommy', { exact: true }).isVisible())
  assert.equal(await dialog.getByLabel(/^Username on /).inputValue(), '')
  await dialog.getByLabel(/^Username on /).fill('friday.tommy')
  await assertReachable(join)
  await back.focus()
  await page.keyboard.press('Enter')
  await address.waitFor()
  assert.equal(await address.inputValue(), 'fridaygames.example:5781')
  assert.equal(await https.inputValue(), '8443')
  assert.ok(await address.evaluate((el) => el === document.activeElement))
  await dialog.getByRole('button', { name: 'Continue' }).click()
  assert.equal(await dialog.getByLabel(/^Username on /).inputValue(), 'friday.tommy')
  await dialog.getByRole('checkbox', { name: 'Remember this profile for Friday Games' }).check()
  await dialog.getByLabel('Invite code').fill('FRIDAY')
  await join.focus()
  await page.keyboard.press('Enter')
  await dialog.waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(() => window.signInRequest), {
    host: 'fridaygames.example',
    port: 5781,
    httpsPort: 8443,
    username: 'friday.tommy',
    mode: 'profile',
    inviteCode: 'FRIDAY',
    profileId: 'primary',
    rememberRevision: 'initial',
  })
})

test('keyring failures explain how to retry without starting a new identity', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName,
    serverName: 'Friday Games',
    serverHost: 'fridaygames.example',
    savedProfile: true,
    profileName: 'Jules',
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page
    .getByRole('navigation', { name: 'Servers' })
    .getByRole('button', { name: 'Friday Games', exact: true })
    .click()
  const options = page.getByRole('button', { name: 'Sign-in options' })
  await options.waitFor()
  const dialog = page.getByRole('dialog')
  for (const [code, message] of [
    [
      'profile_unavailable',
      'Start a Secret Service provider such as GNOME Keyring, then try again.',
    ],
    ['profile_locked', 'Unlock your system keyring, then try again.'],
    [
      'profile_key_missing',
      'Your profile key is missing. Check that you’re using the right system keyring, then try again.',
    ],
    ['profile_cancelled', 'Access to your profile was cancelled. Try again when you’re ready.'],
  ]) {
    await page.evaluate(
      (failure) => {
        const bridge = window.__TAURI_INTERNALS__
        const invoke = bridge.invoke
        bridge.invoke = (command, ...args) => {
          if (command !== 'get_local_profile') return invoke(command, ...args)
          bridge.invoke = invoke
          return Promise.reject(failure)
        }
      },
      { code, message },
    )
    await options.press('Enter')
    await dialog.getByText(message).waitFor()
    await dialog.getByText('Friday Games', { exact: true }).waitFor()
    const retry = dialog.getByRole('button', { name: 'Try again' })
    await assertReachable(retry)
    assert.equal(Math.round((await retry.boundingBox()).y), 249)
    if (process.env.PROFILE_ACCESS_SHOT)
      await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/${code}.png` })
    await page.keyboard.press('Tab')
    assert.ok(await retry.evaluate((el) => el === document.activeElement))
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: 'Join Friday Games' }).waitFor()
    assert.equal(await page.evaluate(() => window.signInRequest), undefined)
    await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.ok(await options.evaluate((el) => el === document.activeElement))
  }
})

test('saved server options confirm the sole profile and return focus at 760 × 600', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  await page.addInitScript(connectRoom, { roomName, savedProfile: true, profileName: 'Jules' })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page
    .getByRole('navigation', { name: 'Servers' })
    .getByRole('button', { name: 'Night Shift', exact: true })
    .click()
  const options = page.getByRole('button', { name: 'Sign-in options' })
  await options.focus()
  await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog')
  const username = dialog.getByLabel('Username on Night Shift')
  await username.waitFor()
  assert.ok(await username.evaluate((el) => el === document.activeElement))
  assert.equal(await dialog.getByRole('button', { name: 'Back', exact: true }).count(), 0)
  await assertReachable(username)
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  assert.ok(await options.evaluate((el) => el === document.activeElement))
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
  await options.click()
  await dialog.getByLabel('Username on Night Shift').waitFor()
  assert.equal(await dialog.getByLabel('Password', { exact: true }).count(), 0)
  await username.fill('jules')
  await assertReachable(dialog.getByRole('button', { name: 'Join with profile' }))
  // Opening the form never signs in or creates a membership by itself.
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
})

test('settings rows leave room for selection and shortcut actions align at both window sizes', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, roomName)
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const native = bridge.invoke
    bridge.invoke = (command, args) => {
      if (command === 'get_local_profile') return Promise.resolve('Jules')
      if (command === 'get_profile_details') return Promise.resolve({ name: 'Jules', photo: null })
      return native(command, args)
    }
  })
  await openDock(page)
  await openAudioSettings(page)
  const dialog = page.getByRole('dialog', { name: 'Settings', exact: true })
  const sections = dialog.getByRole('navigation', { name: 'Settings sections' })
  for (const viewport of [
    { width: 760, height: 600 },
    { width: 1440, height: 900 },
  ]) {
    await page.setViewportSize(viewport)
    for (const theme of ['dark', 'light']) {
      await page.locator('html').evaluate((el, theme) => {
        el.dataset.theme = theme
      }, theme)
      await sections.getByRole('button', { name: 'Profile and devices' }).click()
      await dialog.getByRole('button', { name: 'Manage Jules' }).click()
      const row = dialog.getByRole('button', { name: /^Add another computer/ })
      await row.scrollIntoViewIfNeeded()
      await assertReachable(row)
      await page.mouse.move(0, 0)
      const fill = () => row.evaluate((el) => getComputedStyle(el).backgroundColor)
      const idle = await fill()
      await row.hover()
      const hovered = await fill()
      assert.notEqual(hovered, idle)
      await page.mouse.move(0, 0)
      await row.focus()
      await page.keyboard.press('Tab')
      await page.keyboard.press('Shift+Tab')
      assert.equal(await fill(), hovered)
      const geometry = await row.evaluate((el) => {
        const { height, left, right } = el.getBoundingClientRect()
        const label = el.firstElementChild.getBoundingClientRect()
        const chevron = el.lastElementChild.getBoundingClientRect()
        const css = getComputedStyle(el)
        return [
          height,
          label.left - left,
          right - chevron.right,
          el.matches(':focus-visible'),
          css.outlineWidth,
          css.outlineStyle,
          css.outlineColor,
        ]
      })
      assert.deepEqual(geometry, [
        46,
        10,
        10,
        true,
        '2px',
        'solid',
        theme === 'light' ? 'rgb(24, 93, 164)' : 'rgb(165, 207, 255)',
      ])

      for (const [section, first, second] of [
        ['Global shortcuts', 'Cancel', 'Apply'],
        ['Notifications', 'Cancel', 'Save changes'],
      ]) {
        await sections.getByRole('button', { name: section, exact: true }).click()
        const footer = dialog.locator('footer')
        const cancel = footer.getByRole('button', { name: first, exact: true })
        const save = footer.getByRole('button', { name: second, exact: true })
        await assertReachable(cancel)
        await assertActionPair(cancel, save, section === 'Notifications' ? [94, 132] : 132, 36)
        if (section === 'Notifications') {
          assert.ok(await save.isDisabled())
          await dialog.getByRole('switch', { name: 'Desktop notifications' }).click()
          await assertReachable(save)
        }
        const body = dialog.locator('.settings-form > div')
        const initial = await save.boundingBox()
        await body.evaluate((el) => {
          el.scrollTop = el.scrollHeight
        })
        assert.deepEqual(await save.boundingBox(), initial)
        if (section === 'Notifications') await assertReachable(save)
        await cancel.focus()
        await page.keyboard.press('Tab')
        if (section === 'Global shortcuts') {
          assert.ok(await save.isDisabled())
          await dialog.getByRole('button', { name: 'Open Audio' }).click()
          await dialog.getByRole('button', { name: 'Change key' }).waitFor()
        } else {
          assert.ok(await save.evaluate((el) => el.matches(':focus-visible')))
          await cancel.click()
          assert.ok(await save.isDisabled())
        }
      }
      assert.ok(
        await dialog
          .locator('.settings-content')
          .evaluate((el) => el.scrollWidth <= el.clientWidth),
      )
    }
  }
})

test('choose a feed by keyboard while a check is in flight and keep the installed build identity', async (t) => {
  const { page, input } = await startReply(t)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const native = bridge.invoke
    let channel = 'alpha'
    window.updateInstalls = 0
    bridge.invoke = async (command, args) => {
      if (command === 'get_update_channel') return channel
      if (command === 'test_build_identity')
        return {
          version: '0.1.4-alpha.1',
          target: 'x86_64-pc-windows-msvc',
          channel: 'alpha',
          commit: 'eb4167e',
          dirty: false,
          origin: 'github-actions',
          profile: 'release',
        }
      if (command === 'set_update_channel') {
        channel = args.channel
        return
      }
      if (command === 'check_update') {
        if (channel === 'testing') return { enabled: true, version: null, notes: null }
        await new Promise((resolve) => {
          window.finishAlphaCheck = resolve
        })
        return { enabled: true, version: '0.1.4-alpha.2', notes: 'New alpha' }
      }
      if (command === 'install_update') {
        window.updateInstalls++
        return
      }
      return native(command, args)
    }
  })
  await (await openDock(page)).click()
  await page.getByRole('button', { name: 'Updates and build', exact: true }).click()
  const panel = page.getByRole('dialog', { name: 'Settings', exact: true })
  const alpha = panel.getByRole('radio', { name: 'Alpha', exact: true })
  const stable = panel.getByRole('radio', { name: 'Stable', exact: true })
  await panel.locator('dl').getByText('0.1.4-alpha.1', { exact: true }).waitFor()
  assert.ok(await alpha.isChecked())
  await panel.getByRole('button', { name: 'Check for updates' }).click()
  await panel.getByText('Checking for updates…').waitFor()
  await alpha.focus()
  await page.keyboard.press('ArrowUp')
  await panel.getByText('You’re up to date.').waitFor()
  await page.evaluate(() => window.finishAlphaCheck())
  assert.ok(await stable.isChecked())
  assert.ok(await stable.evaluate((el) => el === document.activeElement))
  assert.equal(await panel.getByRole('button', { name: 'Install and restart' }).count(), 0)
  await page.setViewportSize({ width: 1440, height: 900 })
  await stable.press('ArrowDown')
  await panel.getByText('Checking for updates…').waitFor()
  await page.evaluate(() => window.finishAlphaCheck())
  const install = panel.getByRole('button', { name: 'Download update' })
  await install.scrollIntoViewIfNeeded()
  await assertReachable(install)
  const build = panel.locator('dl')
  assert.ok(await build.getByText('Alpha', { exact: true }).isVisible())
  assert.equal(await page.evaluate(() => window.updateInstalls), 0)
  await page.keyboard.press('Escape')
  assert.equal(await input.inputValue(), draft)
})

for (const width of [760, 1440]) {
  test(`update during voice and rejoin muted at ${width}px`, async (t) => {
    const viewport = { width, height: width === 760 ? 600 : 900 }
    const { page, input } = await startReply(t, { roomName, profileName: 'Alex' }, viewport)
    await page.evaluate(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      window.updateRequests = []
      bridge.invoke = async (command, args) => {
        if (command === 'get_update_channel') return 'alpha'
        if (command === 'check_update')
          return { enabled: true, version: '0.1.4-alpha.5', notes: 'Screen sharing fixes' }
        if (command === 'download_update') {
          window.updateRequests.push(command)
          return new Promise((resolve) => {
            window.finishDownload = resolve
          })
        }
        if (command === 'install_update') {
          window.updateRequests.push(args)
          return
        }
        return invoke(command, args)
      }
    })
    const open = async () => {
      await (await openDock(page)).click()
      await page.getByRole('button', { name: 'Updates and build', exact: true }).click()
    }
    const button = (name) => page.getByRole('button', { name, exact: true })
    await open()
    const history = page.getByText('Release history', { exact: true })
    await history.press('Enter')
    const releases = page.locator('.release-history')
    const latest = releases.locator('summary').filter({ hasText: '0.1.4-alpha.5' })
    await latest.press('Space')
    const fix = releases.getByText(/Fixed a freeze/)
    await fix.waitFor()
    assert.ok(await latest.evaluate((el) => el === document.activeElement))
    const earlier = releases.locator('summary').filter({ hasText: '0.1.4-alpha.2' })
    await earlier.press('Enter')
    await releases.getByRole('heading', { name: 'Profiles and settings', exact: true }).waitFor()
    assert.ok(await fix.isVisible())
    assert.ok(await releases.evaluate((el) => el.scrollWidth <= el.clientWidth))
    await history.click()
    await fix.waitFor({ state: 'hidden' })
    assert.deepEqual(await page.evaluate(() => window.updateRequests), [])
    await button('Check for updates').click()
    await button('Download update').click()
    await page.getByText('Downloading and verifying the update…').waitFor()
    await page.keyboard.press('Escape')
    await page.evaluate(() => window.finishDownload())
    assert.equal(await input.inputValue(), draft)
    await open()
    await assertReachable(button('Leave voice and restart'))
    await button('Later').click()
    assert.deepEqual(await page.evaluate(() => window.updateRequests), ['download_update'])
    assert.equal(await page.evaluate(() => window.compactCall.leaves), 0)
    await open()
    await button('Leave voice and restart').click()
    await page.waitForFunction(() => window.updateRequests.length === 2)
    assert.deepEqual(await page.evaluate(() => window.updateRequests[1]), {
      version: '0.1.4-alpha.5',
      leave: { serverId: 'night', channelId: 'voice' },
    })
    const next = await browser.newPage({
      storageState: await page.context().storageState(),
      viewport,
    })
    t.after(() => next.close())
    next.setDefaultTimeout(5000)
    await next.addInitScript(connectRoom, {
      roomName,
      profileName: 'Alex',
      startInVoice: false,
      savedProfile: width === 760,
      buildVersion: '0.1.4-alpha.5',
    })
    await next.goto(page.url())
    const rejoin = next.getByRole('button', { name: 'Rejoin muted' })
    await rejoin.waitFor()
    await assertReachable(rejoin)
    assert.equal(await next.evaluate(() => window.rejoinRequest), undefined)
    assert.equal(await next.evaluate(() => localStorage.getItem('sideband.updateReturn')), null)
    await rejoin.click()
    await next.waitForFunction(() => window.rejoinRequest)
    assert.deepEqual(await next.evaluate(() => window.rejoinRequest), {
      serverId: 'night',
      channelId: 'voice',
      startMuted: true,
      startDeafened: false,
      rejoin: { userId: 'jules', profileId: 'primary' },
    })
    await rejoin.waitFor({ state: 'hidden' })
  })
}

test('navigate settings by keyboard and return to the same draft with the original permissions', async (t) => {
  for (const [width, height, canCreateInvites] of [
    [760, 600, true],
    [1440, 900, false],
  ]) {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, canCreateInvites })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await openGeneral(page)
    const message = page.getByRole('textbox', { name: 'Message', exact: true })
    await message.fill(draft)
    const opener = await openDock(page)
    await opener.press('Enter')
    const dialog = page.getByRole('dialog', { name: /^(Personal settings|Settings)$/ })
    const nav = dialog.getByRole('navigation', { name: 'Settings sections' })
    const current = nav.locator('[aria-current="page"]')
    assert.equal(await current.textContent(), 'Notifications')
    const admin = nav.getByRole('button', { name: 'Server administration' })
    assert.equal(await admin.count(), canCreateInvites ? 1 : 0)
    await nav.getByRole('button', { name: 'Notifications' }).focus()
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: /^Display/ }).waitFor()
    assert.equal(await current.textContent(), 'Display')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: /^Activity/ }).waitFor()
    assert.equal(await current.textContent(), 'Activity')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: /^Privacy/ }).waitFor()
    assert.equal(await current.textContent(), 'Privacy')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: /^Startup/ }).waitFor()
    assert.equal(await current.textContent(), 'Startup and closing')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: 'Updates and build' }).waitFor()
    assert.equal(await current.textContent(), 'Updates and build')
    await page.keyboard.press('Tab')
    await page.keyboard.press('Enter')
    await dialog.getByRole('heading', { name: 'Help', exact: true }).waitFor()
    assert.equal(await current.textContent(), 'Help')
    if (canCreateInvites) {
      await page.keyboard.press('Tab')
      await page.keyboard.press('Enter')
      const window = await chooseTool(page, 'Invites')
      assert.deepEqual(await window.locator('nav div > button').allTextContents(), ['Invites'])
      await page.keyboard.press('Escape')
      await window.waitFor({ state: 'hidden' })
      assert.equal(await current.textContent(), 'Help')
      assert.ok(await admin.evaluate((el) => el === document.activeElement))
    }
    await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'hidden' })
    assert.ok(await opener.evaluate((el) => document.activeElement === el))
    assert.equal(await message.inputValue(), draft)
    await assertReachable(page.getByRole('button', { name: 'Leave voice', exact: true }))
  }
})

test('compact administration keeps one window for the permitted tools and returns to Settings', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName,
    permissions: { canModerateMembers: true, canManageRoles: true, canViewAuditLog: true },
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await (await openDock(page)).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  const admin = settings.getByRole('button', { name: 'Server administration', exact: true })
  assert.equal((await admin.boundingBox()).height, 32, 'The sidebar label fits on one line')
  await admin.click()
  const window = await chooseTool(page, 'Roles and permissions')
  const picker = window.locator('.admin-title [aria-expanded]')
  await picker.press('Enter')
  const rows = window.getByRole('navigation', { name: 'Administration sections' })
  assert.deepEqual(await rows.getByRole('button').allTextContents(), [
    'Members',
    'Roles and permissions',
    'Invites',
    'Audit log',
    'Cancel',
  ])
  assert.ok(await rows.locator('[aria-current]').evaluate((el) => el === document.activeElement))
  await page.keyboard.press('Escape')
  await rows.waitFor({ state: 'hidden' })
  for (const name of ['Members', 'Invites', 'Audit log', 'Roles and permissions']) {
    await chooseTool(page, name)
    assert.equal(await window.locator('dialog[open]').count(), 0)
    assert.ok(
      await window.locator('.admin-title h2').evaluate((el) => el === document.activeElement),
    )
  }
  await page.keyboard.press('Escape')
  await window.waitFor({ state: 'hidden' })
  assert.ok(await admin.evaluate((el) => el === document.activeElement))
})

test('start with the invitation and keep the verified server during profile linking', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, { roomName, firstJoin: true, registrationMode: 'invite' })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
  const dialog = page.getByRole('dialog').first()
  await dialog.getByRole('heading', { name: 'Join a server' }).waitFor()
  const address = dialog.getByLabel('Server address or invitation')
  await assertReachable(address)
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/welcome.png` })
  await address.evaluate((field) => {
    const data = new DataTransfer()
    data.setData('text/plain', 'https://fridaygames.example/join#Qj5aBXoMRZ0rjx2-D4_Gww')
    field.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, clipboardData: data }))
  })
  await dialog.getByRole('button', { name: 'Check server' }).press('Enter')
  const name = dialog.getByRole('textbox', { name: 'Profile name' })
  await name.waitFor()
  assert.ok(await name.evaluate((el) => el === document.activeElement))
  await name.fill('Tommy')
  assert.ok(await dialog.getByRole('button', { name: 'Join Friday Games' }).isDisabled())
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/name.png` })
  await dialog.getByRole('button', { name: 'I already have a profile' }).click()
  await assertReachable(dialog.getByRole('button', { name: 'Restore from backup' }))
  const link = dialog.getByRole('button', { name: 'Link this computer', exact: true })
  await assertReachable(link)
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/profile-choice.png` })
  await link.click()
  const pairing = page.getByRole('dialog', {
    name: /Friday Games · fridaygames.example:443 · Invitation ready/,
  })
  async function manualEntry() {
    await pairing.getByText('I have a link or code').click()
    await pairing.getByText('Enter an address and code instead').click()
  }
  await manualEntry()
  const relay = pairing.getByLabel('Server address')
  await relay.waitFor()
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/link.png` })
  await page.keyboard.press('Escape')
  await pairing.waitFor({ state: 'hidden' })
  await dialog.getByRole('button', { name: 'Back', exact: true }).click()
  assert.equal(await name.inputValue(), 'Tommy')
  await dialog.getByRole('button', { name: 'I already have a profile' }).click()
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    let linked = false
    bridge.invoke = async (command, args) => {
      if (command === 'pair_join') return { kind: 'ready' }
      if (command === 'pair_update' && args.action === 'install') {
        linked = true
        return { kind: 'linked', name: 'Jules' }
      }
      if (linked && command === 'get_local_profile') return 'Jules'
      if (linked && command === 'server_profile_choices')
        return {
          profiles: [{ id: 'primary', name: 'Jules', username: null, photo: null }],
          revision: 'linked',
        }
      return invoke(command, args)
    }
  })
  await link.click()
  await manualEntry()
  await relay.fill('relay.example')
  await pairing.getByLabel('One-time code').fill('ABCD')
  await pairing.getByRole('button', { name: 'Continue' }).click()
  await pairing.getByRole('button', { name: 'Finish setup' }).click()
  await pairing.waitFor({ state: 'hidden' })
  assert.equal(await dialog.getByLabel('Username on Friday Games').inputValue(), '')
  await dialog.getByRole('button', { name: 'Edit', exact: true }).click()
  assert.equal(await dialog.getByLabel('Invite code').inputValue(), 'Qj5aBXoMRZ0rjx2-D4_Gww')
  assert.equal(await page.evaluate(() => window.signInRequest), undefined)
})

test('reach sync and recovery backup in compact personal settings', async (t) => {
  const { page, dock, input } = await startReply(t)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    bridge.invoke = async (command, args) => {
      if (command === 'get_local_profile') return 'Jules'
      if (command === 'sync_server_list')
        return {
          available: [],
          chosen: null,
          servers: [],
          unchecked: 0,
          profileId: 'primary',
          profileName: 'Jules',
          thisDevice: 'Gaming PC',
          otherDevices: [],
          stored: [],
        }
      return invoke(command, args)
    }
  })
  await openDock(page)
  await openAudioSettings(page)
  const entry = page.getByRole('button', { name: 'Profile and devices', exact: true })
  await assertReachable(entry)
  await entry.click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  assert.equal(await settings.getByRole('button', { name: /^Link existing accounts/ }).count(), 0)
  await settings.getByRole('button', { name: /^Profile sync/ }).click()
  await settings.getByRole('button', { name: 'Manage recovery backup' }).click()
  await assertReachable(settings.getByRole('button', { name: 'Save backup file' }))
  await page.keyboard.press('Escape')
  await settings.waitFor({ state: 'hidden' })
  assert.ok(
    await dock
      .getByRole('button', { name: 'More voice actions' })
      .evaluate((el) => document.activeElement === el),
  )
  assert.equal(await input.inputValue(), draft)
})

test('pairing invitation, matching phrase and approval fit the compact Mac window', async (t) => {
  const { page, dock } = await startReply(t)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const original = bridge.invoke
    bridge.invoke = async (command, args) => {
      if (command === 'get_local_profile') return 'Jules'
      if (command === 'sync_server_list') return { chosen: { id: 'night' } }
      if (command === 'pair_start')
        return {
          kind: 'invite',
          code: 'ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z',
          target: { host: 'relay.example', port: 443, httpsPort: 8443 },
        }
      if (command === 'pair_update' && args.action === 'check')
        return {
          kind: 'review',
          device: 'Gaming PC',
          memberships: 10,
          phrase: 'maple · lantern · river',
        }
      if (command === 'pair_update' && args.action === 'approve') return { kind: 'allowed' }
      return original(command, args)
    }
  })
  await openDock(page)
  await openAudioSettings(page)
  await page.getByRole('button', { name: 'Profile and devices', exact: true }).click()
  await page.getByRole('button', { name: 'Manage Jules' }).click()
  await page.getByRole('button', { name: /^Add another computer/ }).click()
  const dialog = page.getByRole('dialog', { name: 'Settings / Profile and devices' })
  await assertReachable(dialog.getByRole('button', { name: 'Copy private link' }))
  if (process.env.PAIR_SHOT)
    await page.screenshot({ path: process.env.PAIR_SHOT + '/mac-invite.png' })
  await dialog.getByText('relay.example:443?https=8443').waitFor()
  await dialog.getByText('maple · lantern · river').waitFor()
  const allow = dialog.getByRole('button', { name: 'Allow Gaming PC' })
  if (process.env.PAIR_SHOT)
    await page.screenshot({ path: process.env.PAIR_SHOT + '/mac-review.png' })
  assert.ok(await allow.isDisabled())
  await assertActionPair(
    allow,
    dialog.getByRole('button', { name: 'Deny request' }),
    [181, 152],
    42,
    10,
  )
  await assertReachable(dialog.getByRole('button', { name: 'Deny request' }))
  await dialog.getByRole('checkbox').check()
  await assertReachable(allow)
  await allow.click()
  await dialog.getByText('Access approved').waitFor()
})

test('a pairing link opens on first launch and the compact Windows view waits for consent', async (t) => {
  const page = await browser.newPage({
    viewport: { width: 760, height: 600 },
    userAgent:
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/142.0 Safari/537.36',
  })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(() => {
    let linked = false,
      callback = 0
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => ++callback,
      invoke: async (command, args) => {
        if (command === 'current_app_link')
          return 'sideband://pair?relay=relay.example%3A443%3Fhttps%3D8443#ABCD'
        if (command === 'local_profiles')
          return { profiles: linked ? [{ id: 'primary', name: 'Jules' }] : [] }
        if (command === 'get_snapshot') return { servers: [] }
        if (command === 'get_local_profile') return linked ? 'Jules' : null
        if (command === 'pair_join')
          return { kind: 'compare', device: args.name, phrase: 'maple · lantern · river' }
        if (command === 'pair_update' && args.action === 'check') return { kind: 'ready' }
        if (command === 'pair_update' && args.action === 'install') {
          linked = true
          return { kind: 'linked', name: 'Jules' }
        }
        if (command === 'plugin:event|listen') return args.handler
        return null
      },
    }
  })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  const dialog = page.getByRole('dialog', { name: 'Use an existing profile' })
  assert.equal(await dialog.getByLabel('Name this computer').inputValue(), 'Windows PC')
  await assertReachable(dialog.getByRole('button', { name: 'Continue' }))
  await dialog.getByRole('button', { name: 'Continue' }).click()
  await dialog.getByText('maple · lantern · river').waitFor()
  await assertReachable(dialog.getByRole('button', { name: 'Cancel pairing' }))
  const finish = dialog.getByRole('button', { name: 'Finish setup' })
  await finish.waitFor()
  await assertReachable(finish)
  await finish.click()
  await page.getByText('Jules is ready on Windows PC').waitFor()
  await page.getByRole('button', { name: 'Go to Home' }).click()
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
})

test('restore from a verified address, then confirm the restored membership', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(() => {
    let restored = false
    let callback = 0
    const server = {
      id: '[games.example]:443',
      label: 'Friday Games',
      host: 'games.example',
      port: 443,
      httpsPort: 8443,
      profileUsername: 'jules',
      status: { kind: 'disconnected' },
      unread: 0,
    }
    window.profileCalls = []
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => ++callback,
      invoke: async (command, args) => {
        window.profileCalls.push(command)
        switch (command) {
          case 'get_snapshot':
            return { servers: restored ? [server] : [] }
          case 'get_local_profile':
            return restored ? 'Jules' : null
          case 'server_profile_choices':
            return {
              profiles: restored
                ? [{ id: 'primary', name: 'Jules', photo: null, username: 'jules' }]
                : [],
              revision: 'restore',
              conflict: false,
              unavailable: false,
            }
          case 'choose_profile_backup':
            return { id: 'example-file', filename: 'My profile.sideband-backup' }
          case 'restore_profile_backup':
            restored = true
            return 'Jules'
          case 'probe_server':
            return {
              name: server.label,
              capabilities: ['profileSignIn'],
              hasPublicIcon: false,
              registrationMode: 'invite',
              trusted: true,
              publicCertificate: true,
              previousFingerprint: null,
              fingerprint: 'ab'.repeat(32),
            }
          case 'connect':
            window.profileSignIn = args.input
            throw { code: 'connection_lost', message: 'Internal connection error' }
          case 'plugin:event|listen':
            return args.handler
          default:
            return null
        }
      },
    }
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
  await page.getByLabel('Server address or invitation').fill('games.example')
  await page.getByText('Advanced connection options').click()
  await page.getByLabel('HTTPS port').fill('8443')
  await page.getByRole('button', { name: 'Find server' }).click()
  await page.getByRole('button', { name: 'I already have a profile' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Restore from backup' }).click()
  const restore = page.getByRole('button', { name: 'Restore profile', exact: true })
  const back = page
    .getByRole('region', { name: 'Recover your profile' })
    .getByRole('button', { name: 'Back', exact: true })
  assert.equal(await page.getByLabel('Recovery key').count(), 0)
  assert.ok(await restore.isDisabled())
  await assertActionPair(restore, back, 200, 42)
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/choose-backup.png` })
  await page.getByRole('button', { name: 'Choose a backup file…' }).click()
  await page.getByLabel('Recovery key').fill('synthetic test words')
  if (process.env.PROFILE_ACCESS_SHOT)
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/restore.png` })
  await assertActionPair(restore, back, 200, 42)
  await restore.click()
  const installed = page.getByRole('region', { name: 'Welcome back, Jules' })
  if (process.env.PROFILE_ACCESS_SHOT) {
    await installed.waitFor()
    await page.screenshot({ path: `${process.env.PROFILE_ACCESS_SHOT}/restored.png` })
  }
  await installed.getByRole('button', { name: 'Continue', exact: true }).click()
  assert.equal(
    await page.evaluate(() => window.profileCalls.filter((v) => v === 'probe_server').length),
    1,
  )
  assert.equal(await page.evaluate(() => window.profileSignIn), undefined)
  const signIn = page.getByRole('dialog').getByRole('button', { name: 'Connect as jules' })
  await assertReachable(signIn)
  assert.equal(await page.getByLabel('Password', { exact: true }).count(), 0)
  assert.equal(await page.getByLabel('Invite code', { exact: true }).count(), 0)
  await signIn.click()
  await page
    .getByRole('alert')
    .filter({ hasText: 'We lost the connection while joining' })
    .waitFor()
  assert.deepEqual(await page.evaluate(() => window.profileSignIn), {
    host: 'games.example',
    port: 443,
    httpsPort: 8443,
    profileId: 'primary',
    mode: 'linkedProfile',
    username: '',
    inviteCode: '',
  })
})

test('open dock Audio by keyboard, return to the reply, and send it in the call', async (t) => {
  const { page, input, target, send, leave, audio } = await startReply(t)
  await openDock(page)
  const hasFocus = () => audio.evaluate((el) => document.activeElement === el)
  for (let tabs = 0; tabs < 25 && !(await hasFocus()); tabs++) await page.keyboard.press('Tab')
  assert.ok(await hasFocus(), 'Tab from the composer should reach the voice menu')
  await page.keyboard.press('Enter')
  await page.getByRole('menuitem', { name: 'Audio settings' }).press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Settings', exact: true })
  await dialog.waitFor()
  const keys = dialog.getByText('Keyboard shortcuts', { exact: true })
  await keys.press('Enter')
  if (process.env.WELCOME_SHOT) {
    await dialog.getByText('Ctrl/Cmd+Shift+Down', { exact: true }).scrollIntoViewIfNeeded()
    await page.screenshot({ path: `${process.env.WELCOME_SHOT}-keys-760.png` })
  }
  await dialog.getByText('Ctrl/Cmd+Shift+Alt+D', { exact: true }).waitFor()
  await keys.press('Space')
  await page.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  assert.ok(await hasFocus(), 'Escape should return focus to dock Audio')
  assert.equal(await input.inputValue(), draft)
  assert.ok(await target.isVisible())
  await assertReachable(send)
  await assertReachable(leave)
  await send.click()
  await target.waitFor({ state: 'hidden' })
  await page.getByRole('listitem').filter({ hasText: 'Meet you by the north entrance.' }).waitFor()
  const { messagesSent, leaves } = await page.evaluate(() => window.compactCall)
  assert.equal(messagesSent.length, 1)
  const { serverId, channelId, content, replyTo } = messagesSent[0]
  assert.deepEqual(
    { serverId, channelId, content, replyTo },
    { serverId: 'night', channelId: 'general', content: draft, replyTo: '01' },
  )
  assert.equal(await input.inputValue(), '')
  assert.equal(leaves, 0)
  await assertReachable(leave)
  const quote = page.getByRole('button', { name: 'Reply to Mina Who can bring a recorder?' })
  await quote.press('Enter')
  await page.locator('[data-message-id="01"]:focus').waitFor()
  await page.keyboard.press('Escape')
  assert.ok(await input.evaluate((el) => el === document.activeElement))
})

for (const { name, ...size } of voiceSizes)
  test(`voice messages never cover the message box at ${name}`, async (t) => {
    const page = await browser.newPage(size)
    t.after(() => page.close())
    page.setDefaultTimeout(6000)
    const url = 'http://127.0.0.1:' + server.httpServer.address().port
    await checkVoiceMessages(page, url, connectRoom, openGeneral)
  })

for (const { name, ...size } of pageSizes)
  for (const topBar of topBars) {
    const open = async (t) => {
      const page = await browser.newPage(size)
      t.after(() => page.close())
      page.setDefaultTimeout(6000)
      return [page, 'http://127.0.0.1:' + server.httpServer.address().port, connectRoom]
    }
    const at = `at ${name} with ${topBar}`
    test(`voice messages keep every page and control free ${at}`, async (t) =>
      checkVoicePages(...(await open(t)), openGeneral, topBar))
    // Stats are mentioned only once a server is connected.
    if (topBar !== 'Your stats')
      test(`voice messages keep the startup page free ${at}`, async (t) =>
        checkVoiceAtStartup(...(await open(t)), topBar))
    // Rejoin is offered outside voice, and this one starts in voice.
    if (topBar !== 'Rejoin')
      test(`a full message box fits above the longest voice message ${at}`, async (t) =>
        checkFullComposer(...(await open(t)), openGeneral, topBar))
  }

test('leave the call while keeping the two-line reply ready to send', async (t) => {
  const { page, dock, input, target, send, leave } = await startReply(t)
  await leave.click()
  await dock.waitFor({ state: 'hidden' })
  assert.deepEqual(await page.evaluate(() => window.compactCall), {
    messagesSent: [],
    leaves: 1,
    audioTests: 0,
  })
  assert.ok(await target.isVisible())
  assert.equal(await input.inputValue(), draft)
  await assertReachable(send)
})

test('the roster fills after voice resumes without losing an open reply', async (t) => {
  const member = (id, displayName) => ({
    id,
    username: id,
    displayName,
    roleName: 'Members',
    rolePosition: 0,
    roleColor: null,
    presence: 'online',
    activity: '',
    volume: 100,
    localMuted: false,
    canMute: false,
    canMove: false,
    canBan: false,
    canKick: false,
    bot: false,
  })
  const own = member('jules', 'Jules')
  const { page, dock, input, target, send } = await startReply(t, {
    roomName,
    scopedViews: true,
    members: [own],
  })
  await page.evaluate(() => window.roomConnection('reconnecting', 'waiting'))
  await dock.getByText('Your microphone is off while voice reconnects.').waitFor()
  await page.evaluate(() => window.roomConnection('restoring', 'waiting'))
  await dock.getByText(/Rejoining voice/).waitFor()
  await page.evaluate(() => window.roomConnection('connected', 'seated'))
  await dock.getByRole('button', { name: 'Return to ' + roomName, exact: true }).waitFor()
  await page.getByRole('button', { name: 'Members', exact: true }).click()
  const panel = page.getByRole('complementary', { name: 'Members', exact: true })
  await panel.getByRole('heading', { name: 'Members — 1' }).waitFor()
  const roster = [own, member('lina', 'Lina')]
  await page.evaluate((rows) => window.replaceMembers(rows), roster)
  await panel.getByRole('heading', { name: 'Members — 2' }).waitFor()
  roster.push(member('kai', 'Kai'))
  await page.evaluate((rows) => window.replaceMembers(rows), roster)
  await panel.getByRole('heading', { name: 'Members — 3' }).waitFor()
  await page.keyboard.press('Escape')
  await panel.waitFor({ state: 'hidden' })
  assert.equal(await input.inputValue(), draft)
  assert.ok(await target.isVisible())
  assert.ok(await dock.isVisible())
  await assertReachable(send)
})

for (const outcome of ['automatic', 'manual', 'leave while offline']) {
  test(`keep the reply through a dropped call: ${outcome}`, async (t) => {
    const { page, dock, input, target, send, leave } = await startReply(t, {
      roomName,
      scopedViews: true,
    })
    if (outcome === 'manual') {
      await dock.getByRole('button', { name: 'Mute', exact: true }).click()
      await dock.getByRole('button', { name: 'Unmute', exact: true }).waitFor()
    }
    await page.evaluate(() => window.roomConnection('reconnecting', 'waiting'))
    await dock.getByText('Your microphone is off while voice reconnects.').waitFor()
    assert.ok(await send.isDisabled())
    assert.ok(await input.isEditable())
    await input.fill(draft + ' Bring headphones.')
    await input.press('Enter')
    assert.deepEqual(await page.evaluate(() => window.compactCall.messagesSent), [])
    if (outcome === 'leave while offline') {
      await leave.click()
      await dock.waitFor({ state: 'hidden' })
      await page.evaluate(() => window.roomConnection('connected', 'ended'))
    } else {
      await page.evaluate(() => window.roomConnection('restoring', 'waiting'))
      await dock.getByText(/Rejoining voice/).waitFor()
      await assertReachable(send)
      if (outcome === 'automatic') {
        await page.evaluate(() => window.roomConnection('connected', 'seated'))
      } else {
        await page.evaluate(() => window.roomConnection('connected', 'ended'))
        const rejoin = dock.getByRole('button', { name: 'Rejoin voice' })
        await rejoin.waitFor()
        assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
        await assertReachable(rejoin)
        await rejoin.click()
        await dock.getByRole('button', { name: 'Unmute', exact: true }).waitFor()
        assert.deepEqual(await page.evaluate(() => window.rejoinRequest), {
          serverId: 'night',
          channelId: 'voice',
          startMuted: true,
          startDeafened: false,
        })
      }
      await dock.getByRole('button', { name: 'Return to ' + roomName, exact: true }).waitFor()
    }
    assert.ok(await target.isVisible())
    assert.equal(await input.inputValue(), draft + ' Bring headphones.')
    await assertReachable(send)
    await send.click()
    await target.waitFor({ state: 'hidden' })
    const sent = await page.evaluate(() => window.compactCall.messagesSent)
    assert.equal(sent.length, 1)
    assert.equal(sent[0].replyTo, '01')
    assert.equal(sent[0].content, draft + ' Bring headphones.')
    if (outcome === 'leave while offline') assert.ok(await dock.isHidden())
  })
}

for (const selfSigned of [true, false]) {
  const kind = selfSigned ? 'direct' : 'web'
  test(`copy the host’s invitation and join explicitly from the guest’s clipboard (${kind})`, async (t) => {
    const endpoint = { host: 'nightshift.example', port: 443, httpsPort: 8443 }
    const identity = selfSigned ? 'ab'.repeat(32) : 'public'
    const code = 'Qj5aBXoMRZ0rjx2-D4_Gww'
    // Exercise the host-assisted build by default and the matched alpha
    // when the same public URL is set during both the build and this test.
    const install = process.env.VITE_SIDEBAND_INSTALL_URL
    const { page, target, input } = await startReply(t, {
      roomName,
      selfSigned,
      httpsPort: 8443,
      installRevision: install?.split('/').at(-2) ?? null,
    })
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
    await openChannels(page)
    await page.getByRole('button', { name: 'Server menu for Night Shift' }).click()
    await page.getByRole('menuitem', { name: 'Invite a friend', exact: true }).click()
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('button', { name: 'Create invite' }).click()
    const link = dialog.getByRole('button', { name: 'Copy link' })
    const copy = dialog.getByRole('button', { name: 'Copy invitation' })
    const back = dialog.getByRole('button', { name: 'Back to invites' })
    await copy.waitFor()
    const sizes = [
      { width: 760, height: 600 },
      { width: 1440, height: 900 },
    ]
    const shot = async (state) => {
      if (process.env.INVITATION_SHOT)
        await page.screenshot({ path: `${process.env.INVITATION_SHOT}/${kind}-${state}.png` })
    }
    for (const viewport of sizes) {
      await page.setViewportSize(viewport)
      for (const button of [link, copy, back]) await assertReachable(button)
      await shot(viewport.width)
    }
    await page.setViewportSize(sizes[0])
    await link.click()
    await dialog.getByText(selfSigned ? /^Link copied/ : /^Web link copied/).waitFor()
    const url = await page.evaluate(() => navigator.clipboard.readText())
    if (selfSigned) {
      const payload = Buffer.concat([Buffer.from(code, 'base64url'), Buffer.from(identity, 'hex')])
      assert.equal(
        url,
        'sideband://join?address=nightshift.example&https=8443#s.' + payload.toString('base64url'),
      )
    } else assert.equal(url, `https://nightshift.example:8443/join#443:${code}`)
    await shot('copied')
    await copy.click()
    await dialog.getByText(/^Invitation copied/).waitFor()
    const clipboard = (await page.evaluate(() => navigator.clipboard.readText())).replaceAll(
      '\r\n',
      '\n',
    )
    assert.match(clipboard, /Join Night Shift on Sideband/)
    assert.match(clipboard, /Open this link or paste the whole message/)
    assert.match(clipboard, /Server: nightshift.example/)
    assert.ok(clipboard.includes(url))
    assert.match(clipboard, /Expires: .+2026/)
    const webLinks = clipboard.split('\n').filter((line) => line.startsWith('https://'))
    if (!selfSigned) {
      assert.deepEqual(webLinks, [url])
      assert.doesNotMatch(clipboard, /Need the app/)
    } else if (install) {
      assert.deepEqual(webLinks, [install])
      assert.match(clipboard, /Install it first, then return to this message/)
    } else {
      assert.deepEqual(webLinks, [])
      assert.match(clipboard, /Ask me for the installer/)
    }
    await page.evaluate(() => {
      navigator.clipboard.writeText = async () => {
        throw new Error('denied')
      }
    })
    await copy.click()
    const manual = dialog.getByRole('textbox', { name: /Clipboard access is unavailable/ })
    await manual.waitFor()
    assert.equal(await manual.inputValue(), clipboard)
    assert.ok(await manual.evaluate((field) => field.selectionEnd === field.value.length))
    await assertReachable(back)
    await link.click()
    await dialog.getByText('Copy the link manually').waitFor()
    assert.equal(await manual.inputValue(), url)
    assert.ok(
      await manual.evaluate(
        (field) =>
          document.activeElement === field &&
          field.selectionEnd === field.value.length &&
          !field.selectionStart,
      ),
    )
    await shot('manual')
    await back.click()
    assert.ok(await manual.isHidden())
    await dialog.getByRole('button', { name: 'Close', exact: true }).click()
    assert.equal(await input.inputValue(), draft)
    assert.ok(await target.isVisible())
    const guest = await browser.newPage({ viewport: sizes[0] })
    t.after(() => guest.close())
    guest.setDefaultTimeout(5000)
    await guest.addInitScript(connectRoom, {
      roomName,
      firstJoin: true,
      startInVoice: false,
      serverName: 'Night Shift',
      registrationMode: 'invite',
      selfSigned,
    })
    await guest.context().grantPermissions(['clipboard-read', 'clipboard-write'])
    await guest.goto(page.url())
    await guest.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
    await guest.evaluate((text) => navigator.clipboard.writeText(text), clipboard)
    const form = guest.getByRole('dialog')
    await form.getByLabel('Server address or invitation').focus()
    await guest.keyboard.press('ControlOrMeta+v')
    await form.getByText('Invitation code included').waitFor()
    await form.getByText(endpoint.host, { exact: true }).waitFor()
    assert.ok(!(await form.innerText()).includes('/download/'))
    await form.getByText(/Voice port 443.*HTTPS port 8443/).waitFor()
    assert.equal(await guest.evaluate(() => window.probeRequest), undefined)
    await form.getByRole('button', { name: 'Check server' }).click()
    const profileName = form.getByLabel('Profile name')
    await profileName.waitFor()
    assert.deepEqual(await guest.evaluate(() => window.probeRequest), endpoint)
    assert.equal(await guest.evaluate(() => window.probeIdentity), identity)
    const verification = form.getByText(
      selfSigned ? 'Matches your invitation' : 'Verified domain',
      { exact: true },
    )
    assert.ok(await verification.isVisible())
    await profileName.fill('Tommy')
    const username = form.getByLabel(/^Username on /)
    assert.equal(await username.inputValue(), '')
    await username.fill('tommy')
    assert.equal(await form.getByRole('checkbox').count(), 1)
    const join = form.locator('.join-profile-setup .join-primary')
    for (const viewport of sizes) {
      await guest.setViewportSize(viewport)
      await assertReachable(join)
      assert.ok(await verification.isVisible())
    }
    assert.equal(await guest.evaluate(() => window.signInRequest), undefined)
    await join.click()
    await form.waitFor({ state: 'hidden' })
    assert.deepEqual(await guest.evaluate(() => window.signInRequest), {
      ...endpoint,
      username: 'tommy',
      inviteCode: code,
      invitationIdentity: identity,
      mode: 'profile',
      profileId: 'primary',
    })
  })
}

async function pickPhoto(page, picker, color) {
  const png = await page.evaluate((fill) => {
    const canvas = document.createElement('canvas')
    canvas.width = 96
    canvas.height = 48
    const ctx = canvas.getContext('2d')
    ctx.fillStyle = fill
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    return canvas.toDataURL().split(',')[1]
  }, color)
  await picker.setInputFiles({
    name: 'photo.png',
    mimeType: 'image/png',
    buffer: Buffer.from(png, 'base64'),
  })
}

test('profile edits survive settings detours and close requires a deliberate choice', async (t) => {
  for (const width of [760, 1440]) {
    const page = await browser.newPage({ viewport: { width, height: width === 760 ? 600 : 900 } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName,
      profileName: 'Alex Morgan',
      talkingMode: 'vad',
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
    const guard = page.getByRole('dialog', { name: 'Discard profile changes?' })
    const name = page.getByRole('textbox', { name: 'Profile name' })
    const photo = settings.locator('.profile-editor .profile-picture img')
    const open = async () => {
      await openDock(page)
      await openAudioSettings(page)
      await button('Profile and devices').click()
      await page.getByRole('button', { name: /^Manage Alex/ }).click()
      await button('Edit profile').click()
      await name.waitFor()
    }
    const close = button('Close settings')
    await open()
    await name.fill('Alex Fields')
    await pickPhoto(page, settings.getByLabel('Profile photo file'), '#87c2aa')
    await photo.waitFor()
    const chosen = await photo.getAttribute('src')
    await button('Audio').click()
    await page.getByLabel('Talking mode', { exact: true }).waitFor()
    await button('Profile and devices').click()
    assert.equal(await name.inputValue(), 'Alex Fields')
    assert.equal(await photo.getAttribute('src'), chosen)
    const stored = await page.evaluate(() =>
      window.__TAURI_INTERNALS__.invoke('get_profile_details'),
    )
    assert.equal(stored.name, 'Alex Morgan')
    assert.equal(stored.photo, null)
    await button('Notifications').click()
    await page.keyboard.press('Escape')
    await guard.waitFor()
    assert.ok(await button('Keep editing').evaluate((el) => document.activeElement === el))
    await assertReachable(button('Discard changes'))
    await page.keyboard.press('Escape')
    await page.waitForFunction(() =>
      document.activeElement?.matches('.profile-editor input:not([type=file])'),
    )
    assert.equal(await name.inputValue(), 'Alex Fields')
    assert.equal(await photo.getAttribute('src'), chosen)

    // A failed save and an unrelated mic change must each keep the profile draft intact.
    await page.evaluate(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      let fail = true
      bridge.invoke = async (command, args, ...rest) => {
        if (command === 'edit_local_profile' && fail) {
          fail = false
          throw new Error('Could not save the profile')
        }
        return invoke(command, args, ...rest)
      }
    })
    await button('Save profile').click()
    await settings.getByRole('alert').waitFor()
    await button('Audio').click()
    await button('Push-to-talk').click()
    await close.click()
    await page.getByRole('dialog', { name: 'Discard the microphone change?' }).waitFor()
    await button('Discard change').click()
    await guard.waitFor()
    await button('Keep editing').press('Enter')
    assert.equal(await name.inputValue(), 'Alex Fields')
    assert.equal(await photo.getAttribute('src'), chosen)
    await button('Save profile').click()
    await settings.getByRole('heading', { name: 'Profile saved' }).waitFor()
    await close.click()
    await settings.waitFor({ state: 'hidden' })

    await open()
    await button('Remove photo').click()
    await button('Audio').click()
    await button('Profile and devices').click()
    await settings.getByText('Remove from all servers').waitFor()
    assert.equal(await photo.count(), 0)
    await close.click()
    await button('Discard changes').click()
    await settings.waitFor({ state: 'hidden' })
    await open()
    await photo.waitFor()
    assert.equal(await photo.getAttribute('src'), chosen)
    assert.equal(await name.inputValue(), 'Alex Fields')
    await name.fill('Another name')
    await name.fill('Alex Fields')
    await page.keyboard.press('Escape')
    await settings.waitFor({ state: 'hidden' })
  }
})

test('edit, replace and remove the portable profile photo from the rail card', async (t) => {
  for (const width of [760, 1440]) {
    const page = await browser.newPage({ viewport: { width, height: width === 760 ? 600 : 900 } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, profileName: 'Alex Morgan' })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const avatar = page.getByRole('button', { name: /^Open profile for / })
    const card = page.locator('dialog.quick-profile')
    const edit = card.getByRole('button', { name: 'Manage profile' })
    const editor = page.getByRole('dialog', { name: 'Settings', exact: true })
    const close = editor.getByRole('button', { name: 'Close settings', exact: true })
    const picker = editor.getByLabel('Profile photo file')
    const save = editor.getByRole('button', { name: 'Save profile', exact: true })
    const saved = editor.getByRole('heading', { name: 'Profile saved' })
    async function showRail() {
      await openDock(page)
      await assertReachable(avatar)
    }
    await showRail()
    await avatar.press('Space')
    await card.getByRole('heading', { name: 'Alex Morgan' }).waitFor()
    await card.getByText('@jules · Night Shift', { exact: true }).waitFor()
    assert.deepEqual(await card.evaluate((el) => [el.offsetWidth, el.offsetHeight]), [304, 302])
    assert.equal(await card.locator('.profile-picture').textContent(), 'A')
    await assertReachable(card.getByRole('button', { name: 'Linked devices' }))
    await assertReachable(card.getByRole('button', { name: 'Close profile' }))
    assert.ok(await edit.evaluate((el) => el === document.activeElement))
    await page.keyboard.press('Escape')
    assert.ok(await avatar.evaluate((el) => el === document.activeElement))
    await avatar.click()
    await edit.press('Enter')
    await editor.getByRole('button', { name: 'Edit profile' }).click()
    const name = editor.getByRole('textbox', { name: 'Profile name' })
    await name.fill('Alex Fields')
    await pickPhoto(page, picker, '#87c2aa')
    await save.click()
    await saved.waitFor()
    await close.click()
    assert.ok(await avatar.evaluate((el) => el === document.activeElement))
    const first = await avatar.locator('img').getAttribute('src')
    assert.match(first, /^data:image\/jpeg;base64,/)
    await avatar.click()
    assert.equal(await card.locator('img').getAttribute('src'), first)
    await edit.click()
    await editor.getByRole('button', { name: 'Edit profile' }).click()
    await picker.setInputFiles({
      name: 'broken.png',
      mimeType: 'image/png',
      buffer: Buffer.from('broken image'),
    })
    await editor.getByRole('alert').filter({ hasText: 'Could not open this photo.' }).waitFor()
    assert.equal(await editor.locator('.profile-picture img').getAttribute('src'), first)
    await pickPhoto(page, picker, '#ddaa88')
    await save.click()
    await saved.waitFor()
    await close.click()
    const second = await avatar.locator('img').getAttribute('src')
    assert.notEqual(second, first)
    await page.reload()
    await showRail()
    await avatar.press('Enter')
    await card.getByRole('heading', { name: 'Alex Fields' }).waitFor()
    assert.equal(await card.locator('img').getAttribute('src'), second)
    await edit.click()
    await editor.getByRole('button', { name: 'Edit profile' }).click()
    await editor.getByRole('button', { name: 'Remove photo' }).click()
    await editor.getByText('Remove from all servers').waitFor()
    await editor.getByRole('button', { name: 'Remove photo' }).click()
    await saved.waitFor()
    await close.click()
    await page.reload()
    await showRail()
    await avatar.click()
    await card.getByRole('heading', { name: 'Alex Fields' }).waitFor()
    assert.equal(await card.locator('img').count(), 0)
    assert.equal(await avatar.locator('.profile-picture').textContent(), 'A')
    await page.mouse.click(2, 2)
    await card.waitFor({ state: 'hidden' })
    assert.ok(await avatar.evaluate((el) => el === document.activeElement))
  }
})

for (const [width, height] of [
  [760, 600],
  [1440, 900],
]) {
  test(`create a channel from the list and a collapsed category at ${width} × ${height}`, async (t) => {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      categoryName: 'Social',
      permissions: { canManageChannels: true },
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    const list = async () => {
      await openChannels(page)
    }
    await list()
    const root = button('Server menu for Night Shift')
    const category = button('Create channel in Social')
    assert.equal(await button('Create channel').count(), 0)
    await assertReachable(category)
    await root.press('Enter')
    const top = page.getByRole('menuitem', { name: 'Create channel' })
    await assertReachable(top)
    await top.press('Enter')
    const dialog = page.getByRole('dialog', { name: 'Create channel' })
    const field = dialog.getByLabel('Name', { exact: true })
    await dialog.getByText('In Night Shift').waitFor()
    assert.equal(await field.evaluate((el) => el === document.activeElement), true)
    await page.keyboard.press('Escape')
    assert.equal(await root.evaluate((el) => el === document.activeElement), true)
    await button('Direct messages').click()
    await button('New direct message').click()
    await page.getByRole('dialog', { name: 'New conversation' }).waitFor()
    await page.keyboard.press('Escape')
    await list()
    await root.click()
    await top.click()
    await field.fill('set-notes')
    await assertReachable(dialog.getByRole('button', { name: 'Create', exact: true }))
    await field.press('Enter')
    const text = page.getByRole('heading', { name: 'set-notes', exact: true })
    await text.waitFor()
    assert.equal(await text.evaluate((el) => el === document.activeElement), true)
    await list()
    const toggle = page.getByRole('button', { name: 'Social', exact: true })
    await toggle.click()
    assert.equal(await button('Open text channel set-notes').isVisible(), true)
    await category.click()
    await dialog.getByText('In Social').waitFor()
    await field.fill('Studio')
    await dialog.getByRole('radio', { name: 'Text', exact: true }).press('ArrowRight')
    assert.equal(await dialog.getByRole('radio', { name: 'Voice' }).isChecked(), true)
    await dialog.getByRole('button', { name: 'Create', exact: true }).click()
    const voice = page.getByRole('heading', { name: 'Studio', exact: true })
    await voice.waitFor()
    assert.equal(await voice.evaluate((el) => el === document.activeElement), true)
    const dock = page.getByRole('region', { name: 'Voice controls' })
    await dock.getByText('Green Room', { exact: true }).waitFor()
    assert.deepEqual(
      await page.evaluate(() => [window.rejoinRequest ?? null, window.compactCall.leaves]),
      [null, 0],
    )
    await list()
    assert.equal(await toggle.getAttribute('aria-expanded'), 'true')
    assert.equal(await button('Open Studio chat').getAttribute('aria-current'), 'page')
  })
}

test('a link preview card uses the panel, text and border tokens in both themes', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName,
    linkPreview: {
      url: 'https://example.com/field-recording-kit',
      title: 'Field recording checklist',
      description: 'Recorders, batteries and wind covers for location sessions.',
      imageUrl: null,
      siteName: 'example.com',
    },
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await openGeneral(page)
  const card = page.getByRole('complementary', { name: 'Link preview' })
  await card.getByRole('button', { name: 'Field recording checklist' }).waitFor()
  const edges = {}
  for (const theme of ['dark', 'light']) {
    await page.locator('html').evaluate((el, value) => {
      el.dataset.theme = value
    }, theme)
    const style = await card.evaluate((el) => {
      // Resolve each token where the card reads it; chat surfaces re-scope them.
      const token = (name) => {
        const probe = document.createElement('i')
        probe.style.color = `var(${name})`
        el.append(probe)
        const value = getComputedStyle(probe).color
        probe.remove()
        return value
      }
      const css = getComputedStyle(el)
      const sides = ['Top', 'Right', 'Bottom', 'Left']
      const title = getComputedStyle(el.querySelector('.link-headline'))
      return {
        widths: sides.map((side) => css[`border${side}Width`]),
        colors: sides.map((side) => css[`border${side}Color`]),
        border: token('--border'),
        title: [title.color, title.fontWeight],
        background: css.backgroundColor,
        panel: token('--panel'),
        site: getComputedStyle(el.querySelector('.link-source')).color,
        text: token('--text'),
        description: getComputedStyle(el.querySelector('p')).color,
        secondary: token('--secondary'),
      }
    })
    assert.deepEqual(style.widths, ['1px', '1px', '1px', '1px'], theme)
    assert.deepEqual(style.colors, [style.border, style.border, style.border, style.border], theme)
    assert.equal(style.background, style.panel, theme)
    assert.deepEqual(style.title, [style.text, '600'], theme)
    assert.equal(style.site, style.secondary, theme)
    assert.equal(style.description, style.secondary, theme)
    edges[theme] = style.border
  }
  assert.notEqual(edges.dark, edges.light, 'The Edge token follows the theme')
})

test('chat Members fits a single row and returns to the same person in a scrolled roster', async (t) => {
  const own = {
    id: 'jules',
    username: 'riska',
    displayName: 'riska',
    roleName: 'Admin',
    rolePosition: 2,
    roleColor: null,
    presence: 'online',
    activity: 'Soundcheck',
    volume: 100,
    localMuted: false,
    canMute: false,
    canMove: false,
    canBan: false,
    canKick: false,
    bot: false,
  }
  const others = Array.from({ length: 24 }, (_, i) => ({
    ...own,
    id: `id-${i}`,
    username: `listener${i}`,
    displayName:
      i === 23
        ? 'Alex Morgan with a long display name for the last person in the roster'
        : `Listener${i}`,
    roleName: 'Members',
    rolePosition: 0,
    roleColor: '#eeeeee',
    presence: 'offline',
  }))
  for (const [width, height] of [
    [760, 600],
    [1440, 900],
  ]) {
    for (const many of [false, true]) {
      const page = await browser.newPage({ viewport: { width, height } })
      t.after(() => page.close())
      page.setDefaultTimeout(5000)
      await page.addInitScript(connectRoom, {
        roomName,
        startInVoice: false,
        members: many ? [own, ...others] : [own],
      })
      await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
      await openGeneral(page)
      const opener = page.getByRole('button', { name: 'Members', exact: true })
      const composer = page.getByRole('textbox', { name: 'Message', exact: true })
      await composer.fill('Unsent rehearsal note')
      await opener.press('Enter')
      const panel = page.getByRole('complementary', { name: 'Members', exact: true })
      const list = panel.locator('.chat-members-list')
      const row = list.getByRole('button').last()
      const current = many ? others.at(-1) : own
      await panel.getByRole('heading', { name: 'Admin — 1' }).waitFor()
      assert.equal(await panel.getByText('@riska', { exact: true }).count(), 0)
      if (many) {
        await panel.getByRole('heading', { name: 'Members — 24' }).waitFor()
        await row.getByText(current.displayName).waitFor()
        assert.equal(await panel.getByText('@listener0', { exact: true }).count(), 0)
        await list.evaluate((el) => {
          el.scrollTop = el.scrollHeight
        })
      }
      const position = () => list.evaluate((el) => el.scrollTop)
      const top = await position()
      assert.equal(top > 0, many)
      for (const theme of ['dark', 'light']) {
        await page.locator('html').evaluate((el, value) => {
          el.dataset.theme = value
        }, theme)
        await row.hover()
        await row.focus()
        const metrics = await list.evaluate((el) => [
          el.scrollHeight,
          el.clientHeight,
          el.scrollWidth,
          el.clientWidth,
        ])
        assert.equal(metrics[0] > metrics[1], many, 'Only long rosters should scroll')
        assert.equal(metrics[2], metrics[3], 'The full row should fit horizontally')
        const dot = row.getByRole('img', { name: current.presence })
        assert.equal(
          await dot.evaluate((el) => el.parentElement.classList.contains('live-avatar')),
          true,
        )
        assert.equal(
          await row.evaluate(
            (el) =>
              getComputedStyle(el.querySelector('.live-avatar')).backgroundColor !==
              getComputedStyle(el).backgroundColor,
          ),
          true,
        )
      }
      await assertReachable(panel.getByRole('button', { name: 'Close members' }))
      await row.press(many ? 'Space' : 'Enter')
      if (many) await page.getByRole('menuitem', { name: 'View profile' }).click()
      const actions = page.getByRole('dialog', { name: current.displayName, exact: true })
      await actions.getByText('@' + current.username, { exact: true }).waitFor()
      await actions.getByText('Soundcheck', { exact: true }).waitFor()
      await assertReachable(actions.getByRole('button', { name: 'Copy user ID' }))
      if (many) await actions.getByRole('button', { name: 'Close member actions' }).click()
      else await page.keyboard.press('Escape')
      await actions.waitFor({ state: 'detached' })
      assert.equal(await row.evaluate((el) => el === document.activeElement), true)
      assert.equal(await position(), top)
      await page.keyboard.press('Escape')
      await panel.waitFor({ state: 'detached' })
      assert.equal(await opener.evaluate((el) => el === document.activeElement), true)
      assert.equal(await composer.inputValue(), 'Unsent rehearsal note')
    }
  }
})

for (const [width, height] of [
  [760, 600],
  [1440, 900],
]) {
  test(`room settings, access and confirmed deletion at ${width} × ${height}`, async (t) => {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      managedRooms: ['voice'],
      permissions: { canCreateChannels: true },
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await openChannels(page)
    const opener = page.locator('#room-row-voice')
    const item = page.getByRole('menuitem', { name: 'Room settings' })
    await page.locator('#room-row-general').click({ button: 'right' })
    assert.equal(await item.count(), 0)
    await opener.click({ button: 'right' })
    await assertReachable(item)
    await item.click()
    const dialog = page.getByRole('dialog', { name: 'Room settings', exact: true })
    async function reopenWithKeyboard() {
      await dialog.waitFor({ state: 'hidden' })
      await opener.press('Shift+F10')
      // Closing the dialog can restore focus on the next frame. Pressing
      // Enter through the locator would refocus the item and hide a race.
      const focused = await item.evaluate(async (element) => {
        await new Promise(requestAnimationFrame)
        return document.activeElement === element
      })
      assert.ok(focused, 'Room settings must keep keyboard focus after reopening the menu')
      await page.keyboard.press('Enter')
      await dialog.waitFor()
    }
    await dialog.getByText('Green Room · Night Shift').waitFor()
    await assertReachable(button('Save changes'))
    assert.equal(await button('Room admins').count(), 0)
    await button('Access').click()
    await dialog.getByRole('combobox', { name: 'Speak', exact: true }).selectOption('deny')
    await button('Save access').click()
    await reopenWithKeyboard()
    await button('Access').click()
    assert.equal(
      await dialog.getByRole('combobox', { name: 'Speak', exact: true }).inputValue(),
      'deny',
    )
    await dialog.getByRole('button', { name: 'Settings', exact: true }).click()
    await dialog.getByLabel('Topic').fill('Field recording')
    await button('Save changes').click()
    await reopenWithKeyboard()
    assert.equal(await dialog.getByLabel('Topic').inputValue(), 'Field recording')
    await button('Delete room…').click()
    const confirmation = dialog.getByLabel('Type the room name to confirm deletion.')
    await confirmation.fill('Wrong room')
    assert.equal(await button('Delete room').isDisabled(), true)
    await button('Cancel').click()
    await dialog.getByLabel('Name', { exact: true }).waitFor()
    await button('Delete room…').click()
    await confirmation.fill('Green Room')
    await button('Delete room').click()
    await dialog.waitFor({ state: 'hidden' })
    await opener.waitFor({ state: 'detached' })
    assert.equal(await page.evaluate(() => window.compactCall.leaves), 0)
  })
}

test('a manager appoints and removes a room admin and a revoked editor returns to its room', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    managedRooms: ['voice', 'general'],
    permissions: { canManageChannels: true },
    members: [
      {
        id: 'mina',
        username: 'mina',
        displayName: 'Mina',
        roleName: 'Member',
        rolePosition: 0,
        presence: 'online',
        volume: 100,
      },
    ],
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const button = (name) => page.getByRole('button', { name, exact: true })
  await openGeneral(page)
  const opener = button('Room settings for general')
  await opener.click()
  const dialog = page.getByRole('dialog', { name: 'Room settings', exact: true })
  await button('Room admins').click()
  await dialog.getByRole('combobox', { name: 'Member', exact: true }).selectOption('mina')
  await button('Appoint').click()
  await button('Remove Mina (@mina)').click()
  await dialog.getByText('No appointed room admins.').waitFor()
  await dialog.getByRole('button', { name: 'Settings', exact: true }).click()
  await dialog.getByLabel('Name', { exact: true }).fill('pending edit')
  await page.evaluate(() => window.revokeRoom('general'))
  await dialog.getByText('You no longer manage this room.').waitFor()
  assert.equal(await button('Save changes').count(), 0)
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => document.activeElement?.id === 'room-row-general')
})

for (const [width, height] of [
  [760, 600],
  [1440, 900],
]) {
  test(`create a private room and grant and remove an invitation at ${width} × ${height}`, async (t) => {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Lounge',
      startInVoice: false,
      permissions: { canCreateChannels: true, supportsPrivateRooms: true },
      members: [
        {
          id: 'jules',
          username: 'jules',
          displayName: 'Jules',
          roleName: 'Member',
          presence: 'online',
          rolePosition: 0,
        },
        {
          id: 'owen',
          username: 'owen',
          displayName: 'Owen',
          roleName: 'Member',
          presence: 'online',
          rolePosition: 0,
        },
      ],
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await openChannels(page)
    await button('Server menu for Night Shift').click()
    await page.getByRole('menuitem', { name: 'Create channel' }).click()
    const create = page.getByRole('dialog', { name: 'Create channel' })
    assert.equal(await create.getByRole('radio', { name: 'Open', exact: true }).isChecked(), true)
    await create.getByLabel('Name', { exact: true }).fill('Green Room')
    await create.getByRole('radio', { name: 'Voice' }).check()
    await create.getByRole('radio', { name: 'Invite only' }).check()
    await assertReachable(button('Create'))
    await button('Create').click()
    await button('Join voice').waitFor()
    assert.equal(await button('Leave voice').count(), 0)
    if (width > 900) await button('Open Green Room chat (invite only)').waitFor()
    await button('Room settings for Green Room').click()
    await button('Access').click()
    const settings = page.getByRole('dialog', { name: 'Room settings' })
    await settings.getByText('No invited members yet.').waitFor()
    await settings.getByRole('combobox', { name: 'Member', exact: true }).selectOption('owen')
    await assertReachable(button('Invite to room'))
    await button('Invite to room').click()
    await button('Remove Owen (@owen)').click()
    await settings.getByText('No invited members yet.').waitFor()
    await settings.getByRole('combobox', { name: 'Connect', exact: true }).selectOption('allow')
    await button('Save access').click()
    await settings.waitFor({ state: 'detached' })
  })
}

test('a live invitation adds a room, chat waits for Join voice, and removal closes the active room', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Green Room',
    privateRooms: ['voice'],
    startInVoice: false,
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const row = button('Open Green Room chat (invite only)')
  await row.waitFor()
  await page.evaluate(() => window.setRoomAccess('voice', false))
  await row.waitFor({ state: 'detached' })
  await page.evaluate(() => window.setRoomAccess('voice', true))
  await row.waitFor()
  await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
  await row.click()
  await button('Join voice').waitFor()
  assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
  await button('Join voice').click()
  await page.locator('.voice-dock').getByRole('button', { name: 'Leave voice' }).waitFor()
  await page.evaluate(() => window.setRoomAccess('voice', false))
  await row.waitFor({ state: 'detached' })
  await page
    .locator('.voice-dock')
    .getByRole('button', { name: 'Leave voice', exact: true })
    .waitFor({ state: 'detached' })
  await page.getByRole('heading', { name: 'Welcome', exact: true }).waitFor()
})

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`keyboard onboarding reaches chat before microphone setup at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    page.on('console', (message) => {
      if (['warning', 'error'].includes(message.type())) errors.push(message.text())
    })
    await page.addInitScript(connectRoom, {
      roomName,
      firstJoin: true,
      profileName: 'Jules',
      startInVoice: false,
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
    assert.equal(await page.title(), 'Sideband')
    const dialog = page.getByRole('dialog')
    const address = dialog.getByLabel('Server address or invitation')
    await address.waitFor()
    assert.ok(await address.evaluate((el) => el === document.activeElement))
    await page.keyboard.type('fridaygames.example')
    await page.keyboard.press('Enter')
    const username = dialog.getByLabel(/^Username on /)
    await username.waitFor()
    assert.ok(await username.evaluate((el) => el === document.activeElement))
    assert.equal(await username.inputValue(), '')
    if (process.env.PROFILE_ACCESS_SHOT)
      await page.screenshot({
        path: `${process.env.PROFILE_ACCESS_SHOT}/join-${viewport.width}.png`,
      })
    await page.keyboard.type('jules')
    await assertReachable(dialog.getByRole('button', { name: 'Join with profile' }))
    await page.keyboard.press('Enter')
    await dialog.waitFor({ state: 'hidden' })
    const welcome = page.getByRole('heading', { name: 'Welcome', exact: true })
    await welcome.waitFor()
    assert.ok(await welcome.evaluate((el) => el === document.activeElement))
    await page.getByRole('button', { name: 'Open #general', exact: true }).press('Enter')
    const input = page.getByRole('textbox', { name: 'Message', exact: true })
    await input.focus()
    await page.keyboard.type('Hello from chat')
    await page.keyboard.press('Enter')
    await page.waitForFunction(() => window.compactCall.messagesSent.length === 1)
    assert.equal(
      await page.evaluate(() => window.compactCall.messagesSent[0].content),
      'Hello from chat',
    )
    assert.equal(await page.evaluate(() => window.compactCall.audioTests), 0)
    if (viewport.width === 760) await openChannels(page)
    await page.getByRole('button', { name: `Open ${roomName} chat` }).press('Enter')
    const joinVoice = page.getByRole('button', { name: 'Join voice', exact: true })
    await joinVoice.waitFor()
    assert.equal(await page.evaluate(() => window.rejoinRequest), undefined)
    await joinVoice.press('Enter')
    await page
      .locator('.voice-dock')
      .getByRole('button', { name: 'Leave voice', exact: true })
      .waitFor()
    assert.equal(await page.locator('vite-error-overlay').count(), 0)
    assert.deepEqual(errors, [])
  })

  test(`keyboard visits Remember before profile sign-in at ${viewport.width} × ${viewport.height}`, async (t) => {
    for (const rememberChoice of [false, true]) {
      const page = await browser.newPage({ viewport })
      t.after(() => page.close())
      await page.addInitScript(connectRoom, {
        roomName,
        firstJoin: true,
        profileName: 'Tommy',
        secondaryProfile: { id: 'studio', name: 'Studio', username: 'desk.mix', photo: null },
      })
      await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
      await page.getByRole('main').getByRole('button', { name: 'Join a server' }).click()
      const dialog = page.getByRole('dialog')
      await dialog.getByLabel('Server address or invitation').fill('fridaygames.example')
      await dialog.getByRole('button', { name: 'Find server' }).click()
      const heading = dialog.getByRole('heading', { name: 'Choose a profile' })
      await heading.waitFor()
      const check = dialog.getByRole('checkbox', { name: 'Remember for this server', exact: true })
      const tommy = dialog.getByRole('button', { name: /Tommy @riska/ })
      const studio = dialog.getByRole('button', { name: /Studio @desk.mix/ })
      assert.ok(await heading.evaluate((el) => document.activeElement === el))
      assert.equal(await check.isChecked(), false)
      await assertReachable(check)
      await assertReachable(studio)
      const explanation = dialog.getByText(
        'Use this profile on your paired devices the next time you connect.',
        { exact: true },
      )
      assert.equal(
        await check.getAttribute('aria-describedby'),
        await explanation.getAttribute('id'),
      )
      const hintBounds = await explanation.boundingBox()
      assert.ok(hintBounds.y + hintBounds.height < (await tommy.boundingBox()).y)
      const tree = await dialog.ariaSnapshot()
      assert.match(tree, /checkbox "Remember for this server"[\s\S]*button "Tommy/)
      await page.keyboard.press('Tab')
      assert.ok(await check.evaluate((el) => document.activeElement === el))
      if (rememberChoice) {
        await page.keyboard.press('Space')
        assert.ok(await check.isChecked())
      }
      await page.keyboard.press('Tab')
      assert.ok(await tommy.evaluate((el) => document.activeElement === el))
      await page.keyboard.press('Tab')
      assert.ok(await studio.evaluate((el) => document.activeElement === el))
      assert.equal(await page.evaluate(() => window.signInRequest), undefined)
      await page.keyboard.press('Enter')
      await dialog.waitFor({ state: 'hidden' })
      const request = await page.evaluate(() => window.signInRequest)
      assert.equal(request.mode, 'linkedProfile')
      assert.equal(request.profileId, 'studio')
      assert.equal(request.rememberRevision, rememberChoice ? 'initial' : undefined)
    }
  })
}

test('choose a server profile, recover a declined membership and edit the next default at 760 × 600', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4000)
  await page.addInitScript(() => {
    let callback = 0
    let defaultId = null
    const profiles = [
      { id: 'primary', name: 'Tommy', username: 'riska', photo: null },
      { id: 'studio', name: 'Studio', username: 'desk.mix', photo: null },
    ]
    window.profileRequests = []
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
    window.__TAURI_INTERNALS__ = {
      transformCallback: () => ++callback,
      invoke: async (command, args) => {
        if (command === 'plugin:event|listen') return args.handler
        if (command === 'get_snapshot')
          return {
            servers: [
              {
                id: 'games.example:443',
                host: 'games.example',
                port: 443,
                httpsPort: 8443,
                label: 'Friday Games',
                status: { kind: 'disconnected' },
                unread: 0,
                profileUsername: profiles.find((p) => p.id === defaultId)?.username,
                profileSelection: {
                  defaultId,
                  revision: 'rev',
                  memberships: profiles.map(({ id, name }) => ({
                    profileId: id,
                    userId: 'user-' + id,
                    name,
                  })),
                },
              },
            ],
          }
        if (command === 'server_profile_choices')
          return { profiles, defaultId, conflict: !defaultId, unavailable: false, revision: 'rev' }
        if (command === 'get_local_profile') return 'Tommy'
        if (command === 'probe_server')
          return {
            name: 'Friday Games',
            capabilities: ['profileSignIn'],
            trusted: true,
            publicCertificate: true,
            registrationMode: 'invite',
          }
        if (command === 'set_server_default') {
          defaultId = args.profileId
          return
        }
        if (command === 'connect') {
          window.profileRequests.push(args.input)
          throw { code: 'server_1', message: 'Declined' }
        }
        return null
      },
    }
  })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await page
    .getByRole('navigation', { name: 'Servers' })
    .getByRole('button', { name: 'Friday Games', exact: true })
    .click()
  await page.getByRole('button', { name: 'Connect', exact: true }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('heading', { name: 'Choose a profile' }).waitFor()
  await dialog.getByText('Your computers remembered different profiles for Friday Games.').waitFor()
  const studio = dialog.getByRole('button', { name: /Studio @desk.mix/ })
  const remember = dialog.getByRole('checkbox', { name: /Remember for this server/ })
  assert.equal(await remember.isChecked(), false)
  await assertReachable(studio)
  await assertReachable(remember)
  await page.keyboard.press('Tab')
  assert.ok(await remember.evaluate((el) => document.activeElement === el))
  await studio.click()
  await dialog.getByRole('heading', { name: 'Friday Games declined sign-in' }).waitFor()
  assert.deepEqual(
    await page.evaluate(() =>
      window.profileRequests.map((r) => [r.profileId, r.mode, r.rememberRevision ?? null]),
    ),
    [['studio', 'linkedProfile', null]],
  )
  await dialog.getByRole('button', { name: 'Choose a profile' }).click()
  await dialog.getByRole('button', { name: /Tommy @riska/ }).waitFor()
  assert.equal(await studio.count(), 0)
  assert.equal(await remember.count(), 0)
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Connect', exact: true }).click()
  await remember.check()
  await page.keyboard.press('Escape')
  assert.equal(await page.evaluate(() => window.profileRequests.length), 1)
  await page.getByRole('button', { name: 'Connect', exact: true }).click()
  assert.equal(await remember.isChecked(), false)
  await remember.check()
  await studio.click()
  await dialog.getByRole('heading', { name: 'Friday Games declined sign-in' }).waitFor()
  assert.equal(await page.evaluate(() => window.profileRequests[1].rememberRevision), 'rev')
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Server menu for Friday Games' }).click()
  await page.getByRole('menuitem', { name: 'Default profile…' }).click()
  await dialog.getByRole('button', { name: /Studio @desk.mix/ }).click()
  const direct = page.getByRole('button', { name: 'Connect as Studio' })
  await direct.waitFor()
  assert.equal(await page.evaluate(() => window.profileRequests.length), 2)
  await direct.click()
  await dialog.getByRole('heading', { name: 'Friday Games declined sign-in' }).waitFor()
  assert.equal(await page.evaluate(() => window.profileRequests[2].defaultRevision), 'rev')
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Server menu for Friday Games' }).click()
  await page.getByRole('menuitem', { name: 'Default profile…' }).click()
  await dialog.getByRole('button', { name: 'Ask each time' }).click()
  await page.getByRole('button', { name: 'Connect', exact: true }).waitFor()
})

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`protect backup words and resume the requested destination at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, profileName: 'Jules' })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page.evaluate(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      window.backupCount = 0
      Object.defineProperty(navigator, 'clipboard', { value: { writeText: async () => {} } })
      bridge.invoke = async (command, args) =>
        command === 'save_profile_backup'
          ? {
              filename: `Example-${++window.backupCount}.sideband-backup`,
              words: 'maple river linen field dawn echo cedar amber shore reed rain paper',
            }
          : invoke(command, args)
    })
    const button = (name) => page.getByRole('button', { name, exact: true })
    await (await openDock(page)).click()
    await button('Profile and devices').click()
    await button('Manage Jules').click()
    const start = async () => {
      await page.getByRole('button', { name: /^Manage backup/ }).click()
      await button('Save backup file').click()
      await page.getByRole('heading', { name: 'Keep your recovery words' }).waitFor()
    }
    await start()
    const key = page.getByLabel('Recovery words', { exact: true })
    const words = await key.textContent()
    const confirm = page.getByRole('dialog', { name: 'Leave before saving the words?' })
    const safe = button('Return to recovery words')
    for (const trigger of ['Back to Jules', 'Close settings', 'Escape', 'Audio']) {
      if (trigger === 'Escape') await page.keyboard.press('Escape')
      else await button(trigger).click()
      await confirm.waitFor()
      assert.match(await confirm.textContent(), /Example-1\.sideband-backup/)
      assert.ok(await safe.evaluate((el) => el === document.activeElement))
      if (trigger === 'Close settings') await safe.press('Enter')
      else await page.keyboard.press('Escape')
      await confirm.waitFor({ state: 'hidden' })
      assert.equal(await key.textContent(), words)
      if (trigger === 'Back to Jules') await button('Copy words').click()
      await page.getByText('Words copied. Paste them somewhere safe before you leave.').waitFor()
    }
    await button('Audio').click()
    await button('Leave backup').click()
    await page.getByRole('group', { name: 'Talking mode' }).waitFor()
    assert.equal(await key.count(), 0)
    await button('Profile and devices').click()
    await button('Manage Jules').click()
    await start()
    await button('I saved my key').click()
    await page.getByRole('heading', { name: 'Your backup is ready' }).waitFor()
    assert.equal(await key.count(), 0)
    await button('Done').click()
    await page.getByRole('button', { name: /^Manage backup/ }).waitFor()
    let count = 2
    for (const exit of ['Back to Jules', 'Profile and devices', 'Close settings', 'Escape']) {
      await start()
      count++
      if (exit === 'Escape') await page.keyboard.press('Escape')
      else await button(exit).click()
      await button('Leave backup').press('Enter')
      if (exit === 'Close settings' || exit === 'Escape') {
        await page
          .getByRole('dialog', { name: 'Settings', exact: true })
          .waitFor({ state: 'hidden' })
        await (await openDock(page)).click()
        await button('Profile and devices').click()
        await button('Manage Jules').click()
      }
      if (exit === 'Profile and devices') await button('Manage Jules').click()
      await page.getByRole('button', { name: /^Manage backup/ }).waitFor()
      assert.equal(await key.count(), 0)
      assert.equal(await page.evaluate(() => window.backupCount), count)
    }
  })

  test(`review the former local shortcut before enabling it in games at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName,
      talkKey: '',
      legacyKey: 'Space',
      startInVoice: false,
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await (await openDock(page)).click()
    const dialog = page.getByRole('dialog', { name: 'Settings', exact: true })
    const button = (name) => dialog.getByRole('button', { name, exact: true })
    await button('Global shortcuts').click()
    await dialog.getByText('Set up once in Audio.').waitFor()
    await button('Open Audio').press('Enter')
    await button('Use Space').press('Enter')
    await dialog.getByText('Use Space outside Sideband?').waitFor()
    await button('Cancel').click()
    const snapshot = () => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('input_snapshot'))
    assert.equal((await snapshot()).preferences.ptt, null)
    await button('Use Space').click()
    await button('Apply').click()
    await dialog.getByText('Listening · Hold Space to speak').waitFor()
    assert.equal((await snapshot()).preferences.ptt.trigger.key, 'Space')
    const shortcuts = dialog.locator('summary', { hasText: 'Keyboard shortcuts' })
    await shortcuts.press('Enter')
    await dialog.locator('.audio-keys').getByRole('button', { name: 'Global shortcuts' }).click()
    await button('Open Audio').waitFor()
    assert.equal(await button('Set shortcut for Push-to-talk').count(), 0)
  })

  test(`choose a key after joining silently at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName: 'Green Room',
      talkKey: '',
      startInVoice: false,
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await openChannels(page)
    await button('Open Green Room chat').click()
    await page
      .locator('#join-guidance', {
        hasText: 'You’ll join with your mic off. Set up a key when you’re ready.',
      })
      .waitFor()
    const prompt = page.getByRole('dialog', { name: 'You joined with your mic off' })
    assert.equal(await prompt.count(), 0)
    await button('Join voice').click()
    await prompt.waitFor()
    await assertReachable(button('Set up key'))
    assert.ok(await button('Set up key').evaluate((el) => document.activeElement === el))
    await page.keyboard.press('Escape')
    await prompt.waitFor({ state: 'hidden' })
    await page.keyboard.press('Space')
    assert.ok(!(await page.evaluate(() => window.pttEvents.includes(true))))
    // Chat opens with the room, and the reminder must not cover it.
    await assertReachable(button('Emoji'))
    await assertReachable(button('Set up key'))
    await button('Set up key').click()
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
    const setup = settings.getByRole('button', { name: 'Set up key', exact: true })
    await setup.waitFor()
    await setup.click()
    await settings.getByText('Press a key or mouse button').waitFor()
    await page.keyboard.press('Escape')
    await setup.click()
    await settings.getByText('Press a key or mouse button').waitFor()
    await page.evaluate(() =>
      window.finishCapture({ label: 'Mouse 4', binding: { trigger: { mouse: 'Back' } } }),
    )
    await settings.getByText('Not listening yet · Apply to use Mouse 4').waitFor()
    const delay = settings.getByRole('spinbutton', { name: 'Release delay' })
    assert.equal(await delay.inputValue(), '150')
    await delay.fill('350')
    await assertReachable(button('Apply'))
    await button('Apply').click()
    await settings.getByText('Listening · Hold Mouse 4 to speak').waitFor()
    await button('Close settings').click()
    await settings.waitFor({ state: 'hidden' })
    // Talking lights the icon and leaves the room name where it is.
    const name = page.locator('.call-identity strong')
    const [quiet, tile] = [
      await name.boundingBox(),
      await page.locator('.call-identity .voice-tile').boundingBox(),
    ]
    await page.evaluate(() => window.emitSpeaking(['jules']))
    await page.locator('.voice-tile[data-talking]').waitFor()
    assert.deepEqual(await name.boundingBox(), quiet)
    assert.ok(tile.x + tile.width <= quiet.x)
    await page.evaluate(() => window.emitSpeaking([]))
    // Close restores button focus. Test typing without activating that button again.
    await page.evaluate(() => document.activeElement.blur())
    await page.keyboard.press('Space')
    assert.deepEqual(await page.evaluate(() => window.pttEvents), [])
    await openDock(page)
    await openAudioSettings(page)
    await settings.getByText('Listening · Hold Mouse 4 to speak').waitFor()
    assert.equal(await delay.inputValue(), '350')
  })

  test(`adjust voice activation sensitivity during a call at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, talkingMode: 'vad' })
    const button = (name) => page.getByRole('button', { name, exact: true })
    const slider = page.getByRole('slider', { name: 'Sensitivity' })
    for (const zoom of [1, 1.25]) {
      await page.setViewportSize({ width: viewport.width / zoom, height: viewport.height / zoom })
      await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
      await openDock(page)
      await openAudioSettings(page)
      await button('Voice activation').click()
      await assertReachable(slider)
      const panel = page.getByRole('dialog', { name: 'Settings', exact: true })
      const sensitivity = panel.locator('.audio-sensitivity')
      await panel.getByText('Mic −58 dBFS').waitFor()
      assert.equal(await sensitivity.getAttribute('data-above'), 'false')
      assert.equal(await button('Test mic').count(), 0)
      await page.evaluate(() => {
        window.activationDbfs = -25
        window.emitSpeaking(['jules'])
      })
      await panel.getByText('Mic −25 dBFS').waitFor()
      await panel.getByText('Transmitting', { exact: true }).waitFor()
      assert.equal(await sensitivity.getAttribute('data-above'), 'true')
      // The call stays open during hangover, even as the live input falls.
      await page.evaluate(() => {
        window.activationDbfs = -63
      })
      await panel.getByText('Mic −63 dBFS').waitFor()
      assert.equal(await sensitivity.getAttribute('data-above'), 'false')
      assert.ok(await panel.getByText('Transmitting', { exact: true }).isVisible())
      await page.evaluate(() => {
        window.activationDbfs = -40
        window.emitSpeaking([])
      })
      await panel.getByText('Mic −40 dBFS').waitFor()
      assert.equal(await sensitivity.getAttribute('data-above'), 'false')
      await slider.press('ArrowRight')
      assert.equal(await slider.getAttribute('aria-valuetext'), 'Threshold −41 dBFS')
      assert.equal(await sensitivity.getAttribute('data-above'), 'true')
      await panel.getByText('Voice activation is on · Using −40 dBFS').waitFor()
      await assertReachable(panel.getByText('Listening', { exact: true }))
      await assertReachable(button('Cancel'))
      await button('Cancel').click()
      assert.equal(await slider.inputValue(), '40')
      await slider.press('ArrowLeft')
      await assertReachable(button('Apply'))
      await button('Apply').click()
      await page.getByText('Applied and saved.').waitFor()
      await button('Close settings').click()
      await button('Mute').click()
      await button('Unmute').waitFor()
      await openAudioSettings(page)
      await button('Voice activation').click()
      assert.equal(await slider.getAttribute('aria-valuetext'), 'Threshold −39 dBFS')
      await panel.getByText('Muted', { exact: true }).waitFor()
      await assertReachable(panel.getByText('You are muted. Others cannot hear you.'))
      assert.equal(await panel.locator('.audio-mic-reading').count(), 0)
      assert.equal(await button('Test mic').count(), 0)
      assert.equal(await page.evaluate(() => window.compactCall.leaves), 0)
      assert.equal(await page.evaluate(() => window.compactCall.audioTests), 0)
    }
  })

  test(`keep live microphone guidance and Apply in view at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, talkingMode: 'vad', migratedOpen: true })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page.evaluate(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      let fail = true
      bridge.invoke = async (cmd, args) => {
        if (cmd === 'save_audio' && fail) {
          fail = false
          throw new Error('Test device unavailable')
        }
        return invoke(cmd, args)
      }
    })
    const button = (name) => page.getByRole('button', { name, exact: true })
    await openDock(page)
    await openAudioSettings(page)
    const mode = button('Push-to-talk')
    await button('Got it').click()
    await button('Close settings').click()
    await openAudioSettings(page)
    await mode.waitFor()
    assert.equal(await button('Got it').count(), 0)
    await mode.click()
    const panel = page.getByRole('dialog', { name: 'Settings', exact: true })
    await panel.getByText('Active now · Voice activation').waitFor()
    await panel.getByText('Space', { exact: true }).waitFor()
    await assertReachable(button('Apply'))
    assert.equal(await page.locator('.settings-content').evaluate((el) => el.scrollTop), 0)
    const guard = page.getByRole('dialog', { name: 'Discard the microphone change?' })
    for (const exit of ['Close settings', 'Notifications', 'Escape']) {
      if (exit === 'Escape') await page.keyboard.press('Escape')
      else await button(exit).click()
      await guard.waitFor()
      assert.ok(await button('Keep editing').evaluate((el) => el === document.activeElement))
      if (exit === 'Notifications') await button('Keep editing').press('Enter')
      else await page.keyboard.press('Escape')
      assert.equal(await mode.getAttribute('aria-pressed'), 'true')
      assert.ok(await mode.evaluate((el) => el === document.activeElement))
    }
    await button('Advanced audio').click()
    await button('Back to Audio').click()
    assert.equal(await mode.getAttribute('aria-pressed'), 'true')
    await button('Cancel').click()
    assert.equal(await mode.getAttribute('aria-pressed'), 'false')
    await mode.click()
    await button('Profile and devices').click()
    await button('Discard change').click()
    await button('Audio').click()
    assert.equal(await mode.getAttribute('aria-pressed'), 'false')
    await mode.click()
    await button('Apply').press('Enter')
    await panel.getByRole('alert').waitFor()
    await panel.getByText('Active now · Voice activation').waitFor()
    assert.equal(await mode.getAttribute('aria-pressed'), 'true')
    await assertReachable(button('Retry'))
    assert.ok(await button('Retry').evaluate((el) => el === document.activeElement))
    await button('Retry').press('Enter')
    await panel.getByText('Listening · Hold Space to speak').waitFor()
    await panel.getByText('Space', { exact: true }).waitFor()
    await page.keyboard.press('Escape')
    await openAudioSettings(page)
    assert.equal(await mode.getAttribute('aria-pressed'), 'true')
    assert.equal(await page.evaluate(() => window.compactCall.leaves), 0)
  })
}

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`nested profile pages name the task and keep the way back at ${viewport.width} × ${viewport.height}`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, profileName: 'Jules' })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page.evaluate(() => {
      const bridge = window.__TAURI_INTERNALS__
      const invoke = bridge.invoke
      bridge.invoke = async (command, args) => {
        if (command === 'sync_server_list')
          return {
            available: [],
            chosen: null,
            servers: [],
            unchecked: 0,
            profileId: 'primary',
            profileName: 'Jules',
            thisDevice: 'Gaming PC',
            otherDevices: [],
            stored: [],
          }
        if (command === 'save_profile_backup')
          return {
            filename: 'Jules.sideband-backup',
            words: 'maple river linen field dawn echo cedar amber shore reed rain paper',
          }
        if (command === 'pair_start')
          return {
            kind: 'invite',
            code: 'ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z',
            target: { host: 'relay.example', port: 443, httpsPort: 8443 },
          }
        return invoke(command, args)
      }
    })
    const button = (name) => page.getByRole('button', { name, exact: true })
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
    const sections = settings.getByRole('navigation', { name: 'Settings sections' })
    const focused = (control) => control.evaluate((el) => el === document.activeElement)
    const headings = () =>
      settings.evaluate((dialog) =>
        Array.from(dialog.querySelectorAll('h1, h2, h3, h4'))
          .filter((heading) => !heading.closest('nav') && heading.getClientRects().length)
          .map((heading) => `${heading.tagName} ${heading.textContent}`),
      )
    // The task is the only h2 outside the grouped navigation. Back precedes it.
    const expectTask = async (task, back = 'Jules') => {
      const heading = settings.getByRole('heading', { level: 2, name: task, exact: true })
      await heading.waitFor()
      assert.ok(await focused(heading), `${task} is focused`)
      assert.deepEqual(
        (await headings()).filter((heading) => /^H[12] /.test(heading)),
        ['H1 Settings', `H2 ${task}`],
      )
      const backButton = button(`Back to ${back}`)
      assert.equal((await backButton.textContent()).trim(), 'Back to ' + back)
      await assertReachable(backButton)
      assert.equal(
        await sections.locator('[aria-current="page"]').textContent(),
        'Profile and devices',
      )
      return { heading, backButton }
    }
    await (await openDock(page)).click()
    await button('Profile and devices').click()
    await settings.getByRole('heading', { level: 2, name: 'Profiles on this computer' }).waitFor()
    await button('Manage Jules').click()
    const pairEntry = settings.getByRole('button', { name: /^Add another computer/ })
    await pairEntry.click()
    const pairing = page.getByRole('dialog', { name: 'Settings / Profile and devices' })
    const noHost = pairing.getByRole('heading', { name: 'No server offers profile sync' })
    await noHost.waitFor()
    assert.ok(await focused(noHost))
    await page.keyboard.press('Tab')
    assert.ok(await focused(pairing.getByRole('button', { name: 'Use a backup file' })))
    await page.keyboard.press('Escape')
    await pairing.waitFor({ state: 'hidden' })
    assert.ok(await focused(pairEntry))
    for (const { row, task, first, step } of [
      {
        row: /^Manage backup/,
        task: 'Back up your profile',
        first: 'Save backup file',
        step: 'Keep your recovery words',
      },
    ]) {
      const entry = settings.getByRole('button', { name: row })
      await entry.click()
      const { backButton } = await expectTask(task)
      // Tab moves on to the task; Shift+Tab reaches Back, then the sections.
      await page.keyboard.press('Tab')
      assert.ok(await focused(button(first)), `${first} follows the heading`)
      await page.keyboard.press('Shift+Tab')
      assert.ok(await focused(backButton), 'Back precedes the task')
      await page.keyboard.press('Shift+Tab')
      assert.ok(
        await page.evaluate(() =>
          document.activeElement?.closest('nav[aria-label="Settings sections"]'),
        ),
      )
      // A new step becomes the heading.
      await button(first).click()
      await expectTask(step)
      {
        await button('I saved my key').click()
        await expectTask('Your backup is ready')
        assert.deepEqual(await headings(), [
          'H1 Settings',
          'H2 Your backup is ready',
          'H3 On your new computer',
        ])
        await button('Done').click()
      }
      await entry.waitFor()
      assert.ok(await focused(entry), `Returning from ${task} focuses its row`)
    }
    // A direct link from Profile sync opens and focuses the backup task.
    await sections.getByRole('button', { name: 'Profile sync' }).click()
    await button('Manage recovery backup').click()
    await expectTask('Back up your profile')
    await page.keyboard.press('Escape')
    await settings.waitFor({ state: 'hidden' })
    // From the avatar card, Back names the device profile it acts on.
    await openDock(page)
    await button('Open profile for Jules').press('Enter')
    await page.getByRole('button', { name: 'Manage profile' }).press('Enter')
    await settings.getByRole('heading', { level: 2, name: 'Jules' }).waitFor()
    const backup = settings.getByRole('button', { name: /^Manage backup/ })
    await backup.click()
    const { backButton } = await expectTask('Back up your profile', 'Jules')
    await backButton.click()
    await settings.getByRole('heading', { level: 2, name: 'Jules' }).waitFor()
    assert.ok(await focused(backup))
  })
}

test('the card follows the selected membership and edits only its selected profile', async (t) => {
  for (const viewport of [
    { width: 760, height: 600 },
    { width: 1440, height: 900 },
  ]) {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, {
      roomName,
      extraServers: 2,
      secondIdentity: { username: 'other.login', displayName: 'Server member', profileId: null },
      profileName: 'Tommy',
      connectedIdentity: {
        username: 'desk.mix',
        displayName: 'Server nickname',
        profileId: 'studio',
      },
      secondaryProfile: { id: 'studio', name: 'Studio', photo: null, username: 'desk.mix' },
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    const button = (name) => page.getByRole('button', { name, exact: true })
    await openChannels(page)
    await button('Server menu for Night Shift').click()
    await page.getByRole('menuitem', { name: 'Default profile…' }).click()
    await page.getByRole('button', { name: /Tommy @riska/ }).click()
    const avatar = button('Open profile for Studio')
    await avatar.press('Enter')
    const card = page.getByRole('dialog', { name: 'Studio', exact: true })
    await card.getByText('@desk.mix · Night Shift').waitFor()
    await card.getByText('Tommy', { exact: true }).waitFor()
    const link = card.getByRole('button', { name: 'Manage profile' })
    assert.ok(await link.evaluate((el) => document.activeElement === el))
    await link.press('Enter')
    await page.getByRole('heading', { name: 'Studio', exact: true }).waitFor()
    await button('Edit profile').click()
    const name = page.getByLabel('Profile name', { exact: true })
    assert.equal(await name.inputValue(), 'Studio')
    await name.fill('Studio Home')
    await button('Save profile').click()
    await page.getByText('Profile saved.', { exact: true }).waitFor()
    await page.keyboard.press('Escape')
    const updated = button('Open profile for Studio Home')
    await updated.waitFor()
    assert.ok(await updated.evaluate((el) => el === document.activeElement))
    await updated.click()
    const editedCard = page.getByRole('dialog', { name: 'Studio Home', exact: true })
    await editedCard.getByText('Tommy', { exact: true }).waitFor()
    await editedCard.getByText('@desk.mix · Night Shift').waitFor()
    await page.keyboard.press('Escape')
    await button('Server 0').click()
    await openChannels(page)
    const otherAvatar = button('Open profile for Server member')
    await otherAvatar.press('Enter')
    const passwordCard = page.getByRole('dialog', { name: 'Server member', exact: true })
    await passwordCard.getByText('@other.login · Server 0').waitFor()
    await passwordCard.getByText('Tommy', { exact: true }).waitFor()
    await page.keyboard.press('Escape')
    await button('Server 1').click()
    const deviceAvatar = button('Open profile for Tommy')
    await deviceAvatar.press('Enter')
    const offline = page.getByRole('dialog', { name: 'Tommy' })
    await offline.getByText('Device profile', { exact: true }).waitFor()
    assert.equal(await offline.locator('.quick-identity p, .profile-picture').count(), 0)
    assert.deepEqual(await offline.evaluate((el) => [el.offsetWidth, el.offsetHeight]), [340, 138])
    await offline.getByRole('button', { name: 'Profile settings' }).press('Enter')
    await button('Edit profile').click()
    assert.equal(await name.inputValue(), 'Tommy')
    await button('Close settings').click()
    assert.ok(await deviceAvatar.evaluate((el) => el === document.activeElement))
  }
})

test('Help reaches member help and guided tests by mouse and keyboard at both window sizes', async (t) => {
  const items = [
    'Join a server',
    'Fix my microphone',
    'Link another computer',
    'User guide',
    'Report a problem',
    'Guided voice tests',
  ]
  for (const [index, viewport] of [
    { width: 760, height: 600 },
    { width: 1440, height: 900 },
  ].entries()) {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName })
    await page.addInitScript(() => {
      window.openedLinks = []
      window.requestedReports = 0
      window.helpProfile = 'Jules'
      const ready = setInterval(() => {
        const bridge = window.__TAURI_INTERNALS__
        if (!bridge || bridge.helpWrapped) return
        clearInterval(ready)
        const invoke = bridge.invoke
        bridge.helpWrapped = true
        bridge.invoke = async (command, args) => {
          if (command === 'open_problem_report') {
            window.requestedReports++
            return
          }
          if (command === 'sync_server_list') return { available: [], chosen: null }
          if (command === 'get_local_profile') return window.helpProfile
          if (command === 'test_build_identity') return { commit: 'unknown', dirty: true }
          if (command === 'open_chat_link') {
            window.openedLinks.push(args.url)
            return
          }
          return invoke(command, args)
        }
      })
    })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await page
      .getByRole('region', { name: 'Voice controls' })
      .getByText(roomName, { exact: true })
      .waitFor()
    const opener = await openDock(page)
    const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
    const help = settings.getByRole('button', { name: 'Help', exact: true })
    const actions = settings.getByRole('group', { name: 'Help' })
    const focused = (locator) => locator.evaluate((el) => document.activeElement === el)
    const action = (name) => actions.getByRole('button', { name, exact: true })

    async function choose(name, keyboard) {
      if (!(await settings.isVisible())) await opener.press('Enter')
      if (!(await actions.isVisible())) await help.press('Enter')
      if (keyboard) {
        await action(items[0]).focus()
        for (let step = 0; step < items.indexOf(name); step++) await page.keyboard.press('Tab')
        assert.ok(await focused(action(name)))
        await page.keyboard.press('Enter')
      } else {
        for (const item of items) await assertReachable(action(item))
        await action(name).click()
      }
    }
    async function closeAndReturn(surface, label) {
      await page.keyboard.press('Escape')
      await surface.waitFor({ state: 'hidden' })
      assert.ok(await focused(label ? action(label) : opener))
    }

    for (const keyboard of [false, true]) {
      await choose('Join a server', keyboard)
      const join = page
        .getByRole('dialog')
        .filter({ has: page.getByLabel('Server address or invitation') })
      await join.waitFor()
      assert.ok(await focused(join.getByLabel('Server address or invitation')))
      await closeAndReturn(join, 'Join a server')

      await choose('Fix my microphone', keyboard)
      const microphone = settings.getByRole('combobox', { name: 'Microphone', exact: true })
      await microphone.waitFor()
      assert.ok(await focused(microphone))
      await assertReachable(microphone)
      await closeAndReturn(settings)

      await choose('Link another computer', keyboard)
      const start = page.getByRole('button', { name: 'Use a backup file' })
      await start.waitFor()
      await assertReachable(start)
      await page.keyboard.press('Escape')
      await start.waitFor({ state: 'hidden' })
      await closeAndReturn(settings)

      await choose('User guide', keyboard)
      await page.waitForFunction((count) => window.openedLinks.length === count, keyboard ? 2 : 1)
      assert.equal(
        await page.evaluate(() => window.openedLinks.at(-1)),
        'https://github.com/tommyri/sideband/blob/main/docs/user-guide.md',
      )
      assert.ok(await focused(action('User guide')))

      await choose('Report a problem', keyboard)
      assert.equal(await page.evaluate(() => window.requestedReports), keyboard ? 2 : 1)
      assert.ok(await focused(action('Report a problem')))
      await page
        .getByRole('region', { name: 'Voice controls' })
        .getByText(roomName, { exact: true })
        .waitFor()
      await choose('Guided voice tests', keyboard)
      const tests = page.getByRole('dialog', { name: 'Guided voice tests' })
      await assertReachable(tests.getByRole('button', { name: 'Start run' }))
      await closeAndReturn(tests, 'Guided voice tests')
    }
  }
})

// FigCraft draws every text style in Inter. The app bundles it, so the rendered face must be
// the bundled font, never an installed Inter, San Francisco or Segoe UI (#76).
test('headings, labels and messages render in the bundled Inter at both window sizes', async (t) => {
  for (const [width, height] of [
    [760, 600],
    [1440, 900],
  ]) {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName, startInVoice: false })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await openGeneral(page)
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('DOM.enable')
    await cdp.send('CSS.enable')
    const renderedFonts = async (locator) => {
      await locator.evaluate((el) => el.setAttribute('data-font-probe', ''))
      const { root } = await cdp.send('DOM.getDocument')
      const { nodeId } = await cdp.send('DOM.querySelector', {
        nodeId: root.nodeId,
        selector: '[data-font-probe]',
      })
      const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId })
      await locator.evaluate((el) => el.removeAttribute('data-font-probe'))
      return fonts.map(({ familyName, isCustomFont }) => ({ familyName, isCustomFont }))
    }
    const assertInter = async (locator) => {
      await page.evaluate(() => document.fonts.ready)
      const fonts = await renderedFonts(locator)
      assert.ok(fonts.length > 0, 'Text must render')
      for (const font of fonts)
        assert.ok(font.isCustomFont && /^Inter\b/.test(font.familyName), JSON.stringify(fonts))
      assert.equal(await locator.evaluate((el) => getComputedStyle(el).fontOpticalSizing), 'none')
    }

    await page.getByRole('heading', { name: 'general', exact: true }).waitFor()
    await assertInter(
      page.getByRole('heading', { name: 'general', exact: true }).locator(':scope > span'),
    )
    await assertInter(page.getByText('Who can bring a recorder?', { exact: true }))
    await assertInter(page.getByRole('button', { name: 'Send', exact: true }))

    await openChannels(page)
    await page.getByRole('button', { name: `Open ${roomName} chat` }).click()
    const room = page.getByRole('heading', { name: roomName, exact: true })
    await room.waitFor()
    await assertInter(room.locator(':scope > span'))
    await assertInter(room.locator('.conversation-server'))
    await assertInter(page.getByRole('button', { name: 'Join voice', exact: true }).locator('span'))
    // The header truncates a long name but keeps the full title accessible.
    const wrap = await room.evaluate((el) => ({
      lines: Math.round(
        (el.getBoundingClientRect().height -
          el.querySelector('.conversation-server').getBoundingClientRect().height) /
          parseFloat(getComputedStyle(el).lineHeight),
      ),
      overflow:
        el.scrollWidth > el.clientWidth || document.documentElement.scrollWidth > innerWidth,
    }))
    assert.deepEqual(wrap, { lines: 1, overflow: false })
    assert.equal(await room.getAttribute('title'), roomName)
    await page.close()
  }
})

// The chat destination and the sidebar server name use the FigCraft text styles: Room
// (Bold 24/32) in the wide header, Heading (Semi Bold 19/26) in the compact header and the
// server menu, Caption (Medium 12/18) for the server label above the compact title, and
// Detail (Regular 13/20) for the Direct messages label and its empty state.
test('chat and sidebar headings use the FigCraft text styles at both window sizes', async (t) => {
  const font = (locator) =>
    locator.evaluate((el) => {
      const { fontWeight, fontSize, lineHeight } = getComputedStyle(el)
      return `${fontWeight} ${fontSize}/${lineHeight}`
    })
  for (const [width, height] of [
    [760, 600],
    [1440, 900],
  ]) {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    page.setDefaultTimeout(5000)
    await page.addInitScript(connectRoom, { roomName })
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await openGeneral(page)
    const title = page.getByRole('heading', { name: 'general', exact: true })
    await title.waitFor()
    const compact = width < 900
    assert.equal(await font(title), '600 19px/26px')
    if (compact) {
      await openChannels(page)
    }
    const serverName = page.getByRole('heading', {
      name: 'Server menu for Night Shift',
      exact: true,
    })
    await serverName.waitFor()
    assert.equal(await font(serverName), '600 19px/26px')
    await page.getByRole('button', { name: 'Direct messages', exact: true }).click()
    const inbox = page.getByRole('region', { name: 'Direct messages' })
    const directMessages = inbox.getByRole('heading', { name: 'Direct messages', exact: true })
    assert.equal(await font(directMessages), '600 19px/26px')
    assert.equal(
      await font(inbox.getByRole('heading', { name: 'No messages yet' })),
      '600 19px/26px',
    )
    const empty = inbox.getByText('Start a conversation on Night Shift.', { exact: true })
    assert.equal(await font(empty), '400 13px/20px')
    await page.close()
  }
})

function member(id, name, canMove = false) {
  return {
    id,
    username: id,
    displayName: name,
    roleName: 'Members',
    roleColor: null,
    rolePosition: 0,
    presence: 'online',
    activity: '',
    canKick: false,
    canBan: false,
    canMute: false,
    canMove,
    volume: 100,
    localMuted: false,
    bot: false,
    deleted: false,
    otherRoles: [],
  }
}

test('a reaction burst reads only the open conversation and preserves the call and reply', async (t) => {
  const { page, input, target, leave } = await startReply(t, {
    roomName,
    extraServers: 1,
    scopedViews: true,
    members: [member('jules', 'Jules'), member('mina', 'Mina'), member('owen', 'Owen')],
  })
  await page.clock.install()
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    const reads = (window.burstReads = {
      get_snapshot: { calls: 0, bytes: 0 },
      get_server_view: { calls: 0, bytes: 0 },
      get_view_updates: { calls: 0, bytes: 0 },
      chat_snapshot: { calls: 0, bytes: 0, channels: [] },
    })
    bridge.invoke = async (command, ...args) => {
      const value = await invoke(command, ...args)
      if (Object.hasOwn(reads, command)) {
        if (command === 'chat_snapshot') reads.chat_snapshot.channels.push(args[0].channelId)
        reads[command].calls++
        reads[command].bytes += new TextEncoder().encode(JSON.stringify(value)).byteLength
      }
      return value
    }
    // One turn keeps the first bridge reply pending throughout the burst.
    for (let i = 0; i < 99; i++) window.setFireCount(i % 2 === 0 ? 1 : 0)
    window.setFireCount(2)
  })
  await page.clock.runFor(250) // Include the scheduled server-view refresh.
  await page.getByRole('button', { name: 'fire, 2 reactions, including yours' }).waitFor()
  const reads = await page.evaluate(() => window.burstReads)
  t.diagnostic(JSON.stringify(reads))
  assert.equal(reads.get_snapshot.calls, 0)
  assert.equal(reads.get_server_view.calls, 0)
  assert.equal(reads.get_view_updates.calls, 0)
  assert.deepEqual(reads.chat_snapshot.channels, ['general', 'general'])
  assert.ok(await input.evaluate((node) => document.activeElement === node))
  assert.equal(await input.inputValue(), draft)
  assert.ok(await target.isVisible())
  await assertReachable(leave)
})

test('drag members between voice rooms: drop states, a refused move and your own seat', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName: 'Lobby',
    members: [
      member('jules', 'Jules', false),
      member('mina', 'Mina', true),
      member('owen', 'Owen', false),
    ],
    extraRooms: [
      { id: 'lounge', name: 'Lounge' },
      { id: 'locked', name: 'Locked', canJoin: false },
    ],
    occupants: [
      { userId: 'mina', channelId: 'voice' },
      { userId: 'owen', channelId: 'lounge' },
    ],
    refuseMove: 'cannot move a higher role',
  })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  const tree = page.locator('#channel-tree')
  const row = (username) => tree.locator('.live-member', { hasText: username })
  const room = (id) => page.locator(`#room-row-${id}`).locator('xpath=../..')
  await row('mina').waitFor()
  assert.equal(await row('mina').getAttribute('draggable'), 'true')
  assert.equal(await row('owen').getAttribute('draggable'), 'false', 'Owen outranks you')
  assert.equal(await row('jules').getAttribute('draggable'), 'true', 'Your own seat')

  const drag = async (username, id) => {
    await row(username).locator('.member-names').hover()
    await page.mouse.down()
    await page.locator(`#room-row-${id}`).hover({ position: { x: 40, y: 10 } })
    await page.locator(`#room-row-${id}`).hover({ position: { x: 60, y: 12 } })
  }
  await drag('mina', 'lounge')
  assert.match(await room('lounge').getAttribute('class'), /drop-room drop-over/)
  assert.match(await room('locked').getAttribute('class'), /drop-room/)
  assert.match(await room('voice').getAttribute('class'), /drop-blocked/, 'Mina is already here')
  assert.equal(await page.locator('#channel-tree .drop-room').count(), 3, 'Only voice rooms')
  await page.mouse.up()
  await page
    .getByText(
      'Couldn’t move Mina to Lounge. Mina has a higher role than yours. You can move members whose highest role is at your level or below.',
    )
    .waitFor()
  assert.equal(await page.locator('#channel-tree .drop-room').count(), 0, 'The drag ended')

  await drag('mina', 'lounge')
  await page.mouse.up()
  await page.waitForFunction(() => window.memberActions.length === 2)
  assert.deepEqual(
    await page.evaluate(() => window.memberActions.map((a) => [a.userId, a.action, a.channelId])),
    [
      ['mina', 'move', 'lounge'],
      ['mina', 'move', 'lounge'],
    ],
  )
  await room('lounge').locator('.live-member', { hasText: 'Mina' }).waitFor()

  await drag('jules', 'locked')
  assert.match(await room('locked').getAttribute('class'), /drop-blocked/)
  await room('locked').getByText('You can’t join this room').waitFor()
  await page.locator('#room-row-lounge').hover({ position: { x: 50, y: 10 } })
  await page.locator('#room-row-lounge').hover({ position: { x: 70, y: 12 } })
  await page.mouse.up()
  await page.waitForFunction(() => window.rejoinRequest?.channelId === 'lounge')
  await room('lounge').locator('.live-member', { hasText: 'Jules' }).waitFor()
  assert.equal(await page.evaluate(() => window.memberActions.length), 2, 'Joining is not a move')
})

// Custom emoji (#78) in place of the shell's emoji set and a few messages.
function withCustomEmoji(manageOwn = false) {
  const base = window.__TAURI_INTERNALS__.invoke
  // Provide local art in the browser in place of the desktop emoji scheme.
  const art =
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 22"><rect x="1" y="4" width="20" height="14" rx="3" fill="#ff776f"/><path fill="white" d="M4 7h14v5H4z"/><rect x="5" y="11" width="12" height="6" rx="2" fill="#242b37"/><circle cx="8" cy="14" r="1.5" fill="white"/><circle cx="14" cy="14" r="1.5" fill="white"/></svg>'
  const src = 'data:image/svg+xml,' + encodeURIComponent(art)
  const emoji = ['tapeloop', 'lgtm'].map((name) => ({
    id: `e-${name}`,
    name,
    attachmentId: `a-${name}`,
    createdBy: manageOwn ? 'jules' : 'owen',
    createdAt: 0,
    mime: 'image/png',
    size: 1,
    width: 64,
    height: 64,
    animated: false,
    src,
    stillSrc: src,
  }))
  const at = Date.now() - 3_600_000
  const row = (id, author, content) => ({
    id,
    content,
    emojiRefs: [...content.matchAll(/:(tapeloop|lgtm):/g)].map((m) => ({
      start: m.index,
      length: m[0].length,
      emojiId: `e-${m[1]}`,
    })),
    channelId: 'general',
    authorId: author,
    username: author,
    authorName: author[0].toUpperCase() + author.slice(1),
    createdAt: at + Number(id) * 60_000,
    editedAt: null,
    deleted: false,
    replyTo: null,
    attachmentCount: 0,
    attachments: [],
    previews: [],
  })
  const messages = [
    row('01', 'mina', 'line one\nline two :tapeloop: end'),
    row(
      '02',
      'owen',
      'para one :tapeloop:\n\npara two <@01ARZ3NDEKTSV4RRFFQ69G5FAV> and [the site](https://example.com) :lgtm:',
    ),
    row('03', 'mina', 'Before the code :tapeloop:\n\n```\nlet a = 1\n```\n\nafter the code'),
    row('04', 'owen', ':lgtm:'),
    row('05', 'mina', 'no emoji here\nsecond line'),
  ]
  const owen = {
    id: 'owen',
    username: 'owen',
    displayName: 'Owen',
    presence: 'online',
    roleName: 'Member',
    activity: null,
  }
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'get_emoji') {
      const limits = manageOwn
        ? { imageBytes: 524288, frames: 100, emoji: 50, addsPer10Minutes: 10 }
        : null
      return { supported: true, current: true, emoji, limits, ceilings: limits }
    }
    const value = await base(command, args, options)
    if (command === 'chat_snapshot') return { ...value, messages, lastRead: '05' }
    if (command === 'get_server_view')
      return {
        ...value,
        members: [
          ...(value.members ?? []),
          owen,
          { ...owen, id: '01ARZ3NDEKTSV4RRFFQ69G5FAV', username: 'sam', displayName: 'Sam' },
        ],
      }
    return value
  }
}

// Runs in the page: copies each selection through the message list's copy
// handler and reports it next to the page's own text for that selection.
function copyCases() {
  const rows = [...document.querySelectorAll('.chat-scroll [role="listitem"]')]
  const rich = (n) => rows.find((row) => row.textContent.includes(n)).querySelector('.chat-rich')
  const [m1, m2, m3, m4, m5] = [
    'line one',
    'para one',
    'Before the code',
    'Owen',
    'no emoji here',
  ].map((text, i) =>
    i === 3
      ? rows
          .filter((r) => r.querySelector('.chat-rich')?.textContent === '')[0]
          .querySelector('.chat-rich')
      : rich(text),
  )
  const first = (el) => {
    const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    return walk.nextNode()
  }
  const between = (from, to) => {
    const range = document.createRange()
    range.setStart(first(from), 0)
    range.setEnd(to, to.childNodes.length)
    return range
  }
  const whole = (el) => {
    const range = document.createRange()
    range.selectNodeContents(el)
    return range
  }
  const atPoints = () => {
    // Both ends on screen, as when dragging.
    const list = document.querySelector('.chat-scroll')
    list.scrollTop += m2.getBoundingClientRect().top - list.getBoundingClientRect().top - 8
    const p = m2.querySelector('p').getBoundingClientRect()
    const e = m4.querySelector('.chat-emoji').getBoundingClientRect()
    const start = document.caretRangeFromPoint(p.left + 1, p.top + p.height / 2)
    const end = document.caretRangeFromPoint(e.right + 4, e.top + e.height / 2)
    const range = document.createRange()
    range.setStart(start.startContainer, start.startOffset)
    range.setEnd(end.startContainer, end.startOffset)
    return range
  }
  const cases = {
    'one paragraph with typed line breaks': () =>
      between(m1.querySelector('p'), m1.querySelector('p')),
    'across paragraphs': () => between(m2.querySelector('p'), m2.querySelectorAll('p')[1]),
    'with a mention and a link': () =>
      between(m2.querySelectorAll('p')[1], m2.querySelectorAll('p')[1]),
    'across a code block': () => between(m3, m3),
    'across messages': () => between(m1, m3),
    'through an emoji-only message': () => between(m3, m5.querySelector('p')),
    'an emoji-only message': () => whole(m4),
    'by pointer from one message to past an emoji in another': atPoints,
    'by keyboard, three lines from the first message': () => {
      const range = document.createRange()
      range.setStart(first(m1), 0)
      return range
    },
    'no custom emoji': () => between(m5.querySelector('p'), m5.querySelector('p')),
  }
  const scroll = document.querySelector('.chat-scroll')
  const results = {}
  for (const [name, make] of Object.entries(cases)) {
    const selection = getSelection()
    selection.removeAllRanges()
    selection.addRange(make())
    if (name.startsWith('by keyboard'))
      for (let i = 0; i < 3; i++) selection.modify('extend', 'forward', 'line')
    const native = selection.toString()
    const page = scroll.innerHTML
    const top = scroll.scrollTop
    const images = [...scroll.querySelectorAll('.chat-emoji img')].filter((img) =>
      selection.getRangeAt(0).intersectsNode(img),
    ).length
    const data = new DataTransfer()
    const event = new ClipboardEvent('copy', {
      clipboardData: data,
      bubbles: true,
      cancelable: true,
    })
    selection.anchorNode.parentElement.dispatchEvent(event)
    results[name] = {
      native,
      copied: event.defaultPrevented ? data.getData('text/plain') : null,
      html: event.defaultPrevented ? data.getData('text/html') : null,
      images,
      mentions: [...scroll.querySelectorAll('.chat-mention')].filter((m) =>
        selection.getRangeAt(0).intersectsNode(m),
      ).length,
      unchanged:
        scroll.innerHTML === page && scroll.scrollTop === top && selection.toString() === native,
    }
  }
  return results
}

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`inline custom emoji keep the plain message at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4000)
    await checkInlineEmoji(
      page,
      `http://127.0.0.1:${server.httpServer.address().port}`,
      openGeneral,
      withCustomEmoji,
    )
  })
}

// The last size is 760 × 600 at 125%.
for (const theme of ['dark', 'light'])
  for (const [width, height, scale] of [
    [760, 600, 1],
    [1440, 900, 1],
    [608, 480, 1.25],
  ])
    test(`emoji suggestions show which key picks at ${width}px, ${theme}`, async (t) => {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: scale })
      t.after(() => page.close())
      page.setDefaultTimeout(4000)
      await checkEmojiSuggestions(
        page,
        `http://127.0.0.1:${server.httpServer.address().port}`,
        openGeneral,
        withCustomEmoji,
        theme,
      )
    })

test('copying custom emoji gives :name: with the page’s own line breaks and spacing', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  await page.addInitScript(connectRoom, { roomName, startInVoice: false })
  await page.addInitScript(withCustomEmoji)
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await openGeneral(page)
  await page.getByText('line two').waitFor()
  await page.waitForFunction(
    () =>
      document.querySelectorAll('.chat-emoji[data-state="loaded"]').length === 5 &&
      getComputedStyle(document.querySelector('.chat-rich p')).whiteSpace === 'pre-wrap',
  )
  const results = await page.evaluate(copyCases)
  const names = /:(tapeloop|lgtm):/g
  assert.equal(
    results['one paragraph with typed line breaks'].copied,
    'line one\nline two :tapeloop: end',
  )
  assert.equal(results['with a mention and a link'].mentions, 1)
  for (const [name, result] of Object.entries(results)) {
    assert.ok(result.unchanged, `${name}: the page and selection are as they were`)
    if (name === 'no custom emoji') {
      assert.equal(result.copied, null, 'A selection without custom emoji copies as the page does')
      continue
    }
    assert.ok(result.images > 0, `${name}: the selection takes in an emoji`)
    assert.equal(result.copied?.match(names)?.length, result.images, `${name}: one name per emoji`)
    assert.equal(result.copied.replace(names, ''), result.native, `${name}: the page's own text`)
    assert.doesNotMatch(result.html, /<img/, name)
  }
  // The hover card stays 8 px inside the window at its right edge.
  const emoji = page.locator('.chat-emoji').last()
  await emoji.evaluate((el) => {
    el.closest('p').style.textAlign = 'right'
  })
  await emoji.hover()
  const card = page.locator('.chat-emoji-tooltip')
  await card.waitFor()
  const { right, width } = await card.evaluate((el) => ({
    right: el.getBoundingClientRect().right,
    width: document.documentElement.clientWidth,
  }))
  assert.equal(right, width - 8)
})

// Reactions (#79) on the conversation's messages, with a server that refuses
// the second different emoji as over the message limit.
function withReactions() {
  const base = window.__TAURI_INTERNALS__.invoke
  const at = Date.now() - 3_600_000
  let reactions = [
    { emoji: '🔥', key: '🔥', count: 4, me: true },
    { emoji: '🎉', key: '🎉', count: 24 },
  ]
  window.reactionCalls = []
  const names = ['Mina', 'Owen', 'Sam', 'Riley', 'Kai', 'Noor', 'Lee', 'Ada', 'Theo', 'Jo']
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'react') {
      window.reactionCalls.push(args.input)
      throw { code: 'message_limit', message: 'message reaction limit', limit: 2 }
    }
    if (command === 'list_reactions')
      return {
        emoji: args.input.emoji,
        key: args.input.emoji,
        count: 24,
        reactors: args.input.limit
          ? names.map((name) => ({ userId: name, name }))
          : [...names, ...Array.from({ length: 14 }, (_, i) => `Member ${i + 1}`)].map((name) => ({
              userId: name,
              name,
            })),
        ...(args.input.limit ? { next: 'more' } : {}),
      }
    const value = await base(command, args, options)
    if (command === 'chat_snapshot')
      return {
        ...value,
        reactions: true,
        canReact: true,
        messages: [
          {
            id: '01',
            content: 'Tonight at nine',
            channelId: 'general',
            authorId: 'owen',
            username: 'owen',
            authorName: 'Owen',
            createdAt: at,
            editedAt: null,
            deleted: false,
            replyTo: null,
            attachmentCount: 0,
            attachments: [],
            previews: [],
            reactions,
          },
        ],
        lastRead: '01',
      }
    return value
  }
}

for (const [width, height] of [
  [1280, 800],
  [760, 600],
])
  test(`reaction counters, who reacted, the picker and the toast sit where the frames put them at ${width} × ${height}`, async (t) => {
    const page = await browser.newPage({ viewport: { width, height } })
    t.after(() => page.close())
    const shot = process.env.REACTIONS_SHOT && `${process.env.REACTIONS_SHOT}-${width}`
    await page.addInitScript(connectRoom, { roomName, startInVoice: false })
    await page.addInitScript(withReactions)
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
    await openGeneral(page)
    await foldChannels(page)
    const fire = page.getByRole('button', { name: 'fire, 4 reactions, including yours' })
    await fire.waitFor()
    const box = (locator) => locator.evaluate((el) => el.getBoundingClientRect().toJSON())
    const style = (locator) =>
      locator.evaluate((el) => {
        const s = getComputedStyle(el)
        return { border: s.borderTopColor, color: s.color, radius: s.borderTopLeftRadius }
      })
    const tada = page.getByRole('button', { name: 'party popper, 24 reactions' })
    const [own, other] = [await box(fire), await box(tada)]
    assert.equal(own.height, 28)
    assert.equal(
      await fire.locator('.reaction-emoji').evaluate((el) => getComputedStyle(el).fontSize),
      '16px',
      'A standard emoji in 16 px text, as the counter component',
    )
    assert.equal(other.left - own.right, 6, 'Counters are 6 px apart')
    assert.equal(own.width, 50, 'A standard emoji counter is 50 px wide')
    const text = await box(page.getByText('Tonight at nine'))
    assert.equal(Math.round(own.top - text.bottom), 8, 'Counters sit 8 px under the text')
    await page.getByText('Tonight at nine').hover()
    const chip = page.locator('.reaction-add')
    assert.equal((await box(chip)).width, 36)
    assert.equal(await chip.getAttribute('aria-expanded'), 'false')
    const mint = await style(fire)
    assert.equal(mint.border, 'rgb(134, 218, 195)')
    assert.equal(mint.color, 'rgb(134, 218, 195)')
    assert.equal(mint.radius, '8px')
    assert.notEqual((await style(tada)).border, mint.border)

    // Who reacted, 10 px below the counter from its left edge.
    await tada.focus()
    const popover = page.locator('.who-reacted')
    await popover.getByText('and 14 others').waitFor()
    const card = await box(popover)
    assert.equal(Math.round(card.top - other.bottom), 10)
    assert.equal(Math.round(card.left), Math.round(other.left))
    assert.equal(card.height, 38, 'One line of names: a 38 px card')
    // The popover renders outside the conversation, with its colours.
    const colours = (locator) =>
      locator.evaluate((el) => {
        const s = getComputedStyle(el)
        return { background: s.backgroundColor, border: s.borderTopColor, color: s.color }
      })
    assert.deepEqual(await colours(popover), {
      background: 'rgb(32, 42, 52)',
      border: 'rgb(52, 65, 78)',
      color: 'rgb(242, 245, 246)',
    })
    assert.equal((await colours(popover.locator('.who-reacted-more'))).color, 'rgb(134, 218, 195)')
    await page.keyboard.press('Escape')
    await popover.waitFor({ state: 'detached' })
    assert.ok(await tada.evaluate((el) => el === document.activeElement))
    // Shown by hover, Escape hides it wherever focus is.
    await tada.evaluate((el) => el.blur())
    await tada.hover()
    await popover.getByText('and 14 others').waitFor()
    await page.keyboard.press('Escape')
    await popover.waitFor({ state: 'detached' })
    await page.mouse.move(0, 0)

    // The picker from the toolbar, right-aligned with it and about 6 px below.
    await page.getByText('Tonight at nine').hover()
    const toolbarAdd = page.locator('.chat-actions .chat-add-reaction')
    await toolbarAdd.click()
    const picker = page.locator('.reaction-picker-anchor')
    await page.getByPlaceholder('Search emoji').waitFor()
    await page.waitForFunction(() => document.activeElement?.placeholder === 'Search emoji')
    const [toolbar, panel] = [
      await box(page.locator('.chat-actions')),
      await box(picker.locator('> *')),
    ]
    assert.ok(Math.abs(panel.right - toolbar.right) <= 2, JSON.stringify({ panel, toolbar }))
    // 420 px tall, 380 in the compact window (frame 35214), 6 px below the
    // toolbar or above it, shrunk to the larger side when neither has room;
    // never over the toolbar.
    const wanted = width < 900 || height < 700 ? 380 : 420
    const below = height - 8 - (toolbar.bottom + 6)
    const above = toolbar.top - 6 - 8
    const fits = below >= wanted ? wanted : above >= wanted ? wanted : Math.max(below, above)
    assert.equal(Math.round(panel.height), Math.round(fits), JSON.stringify({ panel, toolbar }))
    // The emoji list takes the rest, as frame 35214 draws it (227 of 380).
    assert.equal(
      Math.round((await box(picker.locator('.emoji-grid'))).height),
      Math.round(fits) - 153,
    )
    if (below >= wanted || below >= above)
      assert.equal(Math.round(panel.top), Math.round(toolbar.bottom + 6))
    else assert.equal(Math.round(panel.bottom), Math.round(toolbar.top - 6))
    await page.getByText('Choose an emoji to react to Owen’s message.').waitFor()
    await page.keyboard.press('Escape')
    await picker.waitFor({ state: 'detached' })

    // A refused add rolls back and the toast sits 24 px from the right, 16 px
    // above the composer.
    await tada.click()
    const toast = page.locator('.toast')
    await toast
      .getByText(
        'Couldn’t add 🎉. This message already has 2 different reactions, the most Night Shift allows.',
      )
      .waitFor()
    await page.getByRole('button', { name: 'party popper, 24 reactions' }).waitFor()
    await toast.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
    const [placed, composer] = await Promise.all([
      box(toast),
      page
        .locator('.chat form')
        .first()
        .evaluate((el) => el.getBoundingClientRect().toJSON()),
    ])
    const inner = await page.evaluate(() => document.documentElement.clientWidth)
    assert.equal(placed.width, 440)
    assert.equal(placed.height, 66, 'Two lines of text: a 66 px toast')
    assert.deepEqual(await colours(toast), {
      background: 'rgb(32, 42, 52)',
      border: 'rgb(52, 65, 78)',
      color: 'rgb(242, 245, 246)',
    })
    assert.equal((await colours(toast.locator('.toast-icon'))).color, 'rgb(255, 171, 165)')
    assert.equal(Math.round(inner - placed.right), 24)
    assert.equal(Math.round(composer.top - placed.bottom), 16)
    assert.deepEqual(await page.evaluate(() => window.reactionCalls), [
      { serverId: 'night', messageId: '01', emoji: '🎉', add: true },
    ])
    if (shot) await page.screenshot({ path: `${shot}-toast.png` })

    // Everyone who reacted, in a dialog with focus on the first group.
    await tada.focus()
    await page.getByRole('button', { name: 'and 14 others' }).click()
    const dialog = page.getByRole('dialog', { name: 'Reactions' })
    await dialog.getByText('Owen’s message in #general · 28 reactions').waitFor()
    await dialog.getByText('Jo').first().waitFor()
    assert.equal(
      await page.evaluate(() => document.activeElement?.getAttribute('aria-label')),
      'fire, 4 reactions',
    )
    if (shot) await page.screenshot({ path: `${shot}-everyone.png` })
    const sheet = await box(page.locator('.everyone-dialog'))
    assert.equal(sheet.width, 520)
    // As tall as its names, at most 640 px and 20 px clear of the window's edges.
    assert.ok(sheet.height <= Math.min(640, height - 40), JSON.stringify(sheet))
    if (height === 600) assert.deepEqual([sheet.top, sheet.height], [20, 560])
    const close = await box(dialog.getByRole('button', { name: 'Close' }))
    assert.deepEqual([close.width, close.height], [38, 38])
    assert.deepEqual(await colours(page.locator('.everyone-dialog')), {
      background: 'rgb(23, 30, 38)',
      border: 'rgb(52, 65, 78)',
      color: 'rgb(242, 245, 246)',
    })
    const subtitle = dialog.getByText('Owen’s message in #general · 28 reactions')
    assert.equal((await colours(subtitle)).color, 'rgb(183, 194, 202)')
    assert.equal(await subtitle.evaluate((el) => getComputedStyle(el).lineHeight), '20px')
    const [first, second] = await dialog
      .locator('.everyone-group li')
      .evaluateAll((items) => items.slice(0, 2).map((el) => el.getBoundingClientRect().toJSON()))
    assert.equal(first.width, 156)
    assert.equal(second.left - first.left, 160, 'Name columns 160 px apart')
    await page.keyboard.press('Escape')
    await dialog.waitFor({ state: 'detached' })
    await page.waitForFunction(
      () => document.activeElement?.getAttribute('aria-label') === 'party popper, 24 reactions',
    )

    // In the light theme the popover takes the light colours too.
    await page.evaluate(() => document.documentElement.setAttribute('data-theme', 'light'))
    await tada.evaluate((el) => el.blur())
    await tada.focus()
    await popover.getByText('and 14 others').waitFor()
    assert.deepEqual(await colours(popover), {
      background: 'rgb(255, 255, 255)',
      border: 'rgb(181, 188, 185)',
      color: 'rgb(26, 32, 38)',
    })
  })

// The Reactions part of Server settings (#79), with a server whose limits
// are 50 and 23 of 100 and 50.
function withReactionLimits() {
  const base = window.__TAURI_INTERNALS__.invoke
  window.limitCalls = []
  window.__TAURI_INTERNALS__.invoke = async (command, args, options) => {
    if (command === 'get_reaction_limits')
      return {
        revision: 'one',
        limits: { emojiPerMessage: 50, perMember: 23 },
        ceilings: { emojiPerMessage: 100, perMember: 50 },
      }
    if (command === 'set_reaction_limits') {
      window.limitCalls.push(args.input)
      return {
        revision: 'two',
        limits: { emojiPerMessage: args.input.emojiPerMessage ?? 50, perMember: 23 },
        ceilings: { emojiPerMessage: 100, perMember: 50 },
      }
    }
    if (command === 'get_server_settings')
      return {
        fields: {
          name: 'Night Shift',
          description: '',
          iconId: null,
          publicIcon: false,
          profileSync: true,
          registrationMode: 'open',
          revision: '1',
        },
        version: '0.1.0',
        fingerprint: 'ab'.repeat(32),
        icon: null,
        iconWarning: null,
      }
    return base(command, args, options)
  }
}

test('reaction limits keep the frame’s type and spacing inside Server settings at 760 × 600', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, {
    roomName,
    permissions: { canManageServer: true, supportsReactions: true },
  })
  await page.addInitScript(withReactionLimits)
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await (await openDock(page)).click()
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true })
  await settings.getByRole('button', { name: 'Server administration', exact: true }).click()
  await chooseTool(page, 'Server settings')
  const section = page.locator('section.reaction-limits')
  const first = page.getByLabel('Different emoji per message')
  await first.waitFor()
  await page.waitForFunction(
    () => document.getElementById('reaction-limit-emojiPerMessage')?.value === '50',
  )
  // Settings and admin stylesheets style every heading and paragraph on
  // their pages; the section's own rules win.
  const look = (locator) =>
    locator.evaluate((el) => {
      const s = getComputedStyle(el)
      const r = el.getBoundingClientRect()
      return {
        font: `${s.fontSize}/${s.lineHeight}`,
        color: s.color,
        background: s.backgroundColor,
        box: { x: r.left, y: r.top, width: r.width, height: r.height, bottom: r.bottom },
      }
    })
  const heading = await look(section.locator('h3'))
  const description = await look(section.locator('.reaction-limits-description'))
  assert.equal(heading.font, '19px/26px')
  assert.equal(description.font, '13px/20px')
  assert.equal(description.color, 'rgb(183, 194, 202)')
  assert.equal(Math.round(description.box.y - heading.box.bottom), 8)
  const input = await look(first)
  assert.deepEqual([input.box.width, input.box.height], [110, 42])
  assert.equal(input.background, 'rgb(17, 22, 28)')
  const range = await look(page.locator('#reaction-limit-emojiPerMessage-help'))
  assert.equal(range.font, '13px/20px')
  assert.equal(Math.round(range.box.y - input.box.bottom), 8, 'The range sits 8 px under the field')
  const second = await look(page.getByLabel('Reactions per member'))
  assert.equal(Math.round(second.box.x - input.box.x), 239, 'The second column, as drawn')
  const save = section.getByRole('button', { name: 'Save reaction limits' })
  const saveBox = await look(save)
  // The frame's 130 px is a minimum: the longer name is wider.
  assert.ok(saveBox.box.width >= 130, JSON.stringify(saveBox.box))
  assert.equal(Math.round(saveBox.box.y - range.box.bottom), 22, 'Save sits 22 px under the ranges')
  // Nothing edited: nothing to save. The dialog's own Save settings stays.
  assert.equal(await page.getByRole('button', { name: 'Save settings', exact: true }).count(), 1)
  assert.ok(await save.isDisabled())
  await first.fill('40')
  assert.ok(await save.isEnabled())
  await save.click()
  await section.getByText('Reaction limits saved.').waitFor()
  assert.deepEqual(await page.evaluate(() => window.limitCalls), [
    { serverId: 'night', expectedRevision: 'one', emojiPerMessage: 40 },
  ])
})

test('in a window too short for the picker on either side it shrinks beside its message', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 440 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await page.addInitScript(connectRoom, { roomName, startInVoice: false })
  await page.addInitScript(withReactions)
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}`)
  await openGeneral(page)
  await page.getByText('Tonight at nine').hover()
  await page.locator('.chat-actions .chat-add-reaction').click()
  await page.getByPlaceholder('Search emoji').waitFor()
  const box = (selector) =>
    page.locator(selector).evaluate((el) => el.getBoundingClientRect().toJSON())
  const [toolbar, panel] = [await box('.chat-actions'), await box('.reaction-picker-anchor > *')]
  const below = 440 - 8 - (toolbar.bottom + 6)
  const above = toolbar.top - 6 - 8
  assert.ok(Math.max(below, above) < 380, JSON.stringify({ toolbar, below, above }))
  assert.equal(Math.round(panel.height), Math.round(Math.max(200, Math.max(below, above))))
  assert.ok(
    panel.top >= toolbar.bottom + 5 || panel.bottom <= toolbar.top - 5,
    JSON.stringify({ panel, toolbar }),
  )
  // Search, the footer and at least a row of emoji still show.
  assert.ok(await page.getByPlaceholder('Search emoji').isVisible())
  assert.ok(await page.getByText('Choose an emoji to react to Owen’s message.').isVisible())
})

test('Diagnostics follows active streams, previews a private report and clears on disconnect', async (t) => {
  const page = await browser.newPage({ viewport: { width: 960, height: 704 } })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  await checkDiagnostics(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test(`text moderation preserves an emoji reply at ${viewport.width}px`, async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4500)
    await checkTextModeration(
      page,
      `http://127.0.0.1:${server.httpServer.address().port}`,
      openGeneral,
      withCustomEmoji,
    )
  })
}

for (const viewport of [
  { width: 760, height: 600 },
  { width: 1440, height: 900 },
]) {
  test('Server Home layouts and account choices at ' + viewport.width + 'px', async (t) => {
    const page = await browser.newPage({ viewport })
    t.after(() => page.close())
    page.setDefaultTimeout(4000)
    await checkServerHome(page, 'http://127.0.0.1:' + server.httpServer.address().port)
  })
  test(
    'local profile management and equal recovery actions at ' + viewport.width + 'px',
    async (t) => {
      const page = await browser.newPage({ viewport })
      t.after(() => page.close())
      page.setDefaultTimeout(4000)
      await checkLocalProfiles(page, 'http://127.0.0.1:' + server.httpServer.address().port)
    },
  )
}

test('Server Home creates a separate profile and joins without switching', async (t) => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4000)
  await checkEnrollment(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

test('Server Home connects the sole member and keeps management local', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4000)
  await checkHomeManagement(page, 'http://127.0.0.1:' + server.httpServer.address().port)
})

test('guided pairing on first launch connects with the installed membership and stays out of voice', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4500)
  const problems = []
  page.on('pageerror', (err) => problems.push(err.message))
  page.on('console', (msg) => {
    if (['error', 'warning'].includes(msg.type())) problems.push(msg.text())
  })
  await page.addInitScript(connectRoom, {
    roomName,
    profileName: 'Tommy',
    savedProfile: true,
    startInVoice: false,
  })
  await page.addInitScript(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    let linked = false
    bridge.invoke = async (command, args) => {
      if (!linked && command === 'get_snapshot') return { servers: [] }
      if (!linked && command === 'local_profiles') return { profiles: [] }
      if (!linked && (command === 'get_local_profile' || command === 'get_profile_details'))
        return null
      if (command === 'pair_join') {
        window.joinedWith = args
        return { kind: 'compare', device: args.name, phrase: 'maple · lantern · river' }
      }
      if (command === 'pair_update') {
        if (args.action === 'check') return { kind: 'ready' }
        if (args.action === 'install') {
          linked = true
          return { kind: 'linked', name: 'Tommy' }
        }
      }
      if (command === 'connect') window.connection = args
      const result = await invoke(command, args)
      if (command === 'get_snapshot')
        result.servers[0].profileSelection.memberships[0].username = 'tommy'
      return result
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const shot = async (name) => {
    if (process.env.PAIR_SHOT)
      await page.screenshot({ path: process.env.PAIR_SHOT + '/win-' + name + '.png' })
    assert.equal(
      await page.evaluate(() => {
        const el = document.querySelector('dialog[open]') || document.querySelector('main')
        return el.scrollWidth > el.clientWidth
      }),
      false,
    )
  }
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await button('I already use Sideband').waitFor()
  assert.match(await page.title(), /Sideband/i)
  await shot('launch')
  await page.setViewportSize({ width: 1280, height: 800 })
  await shot('wide')
  await page.setViewportSize({ width: 760, height: 600 })
  await button('I already use Sideband').click()
  await shot('guide')
  await button('I have a link or code').click()
  const input = page.getByLabel('Private link', { exact: true })
  await input.fill('nightshift.example')
  assert.ok(await button('Continue').isDisabled())
  await input.fill('sideband://pair?relay=nightshift.example%3A443#ABCDE-FGHIJ-KLMNO-PQRST-UVWXY-Z')
  await page.getByLabel('Name this computer').fill('Gaming PC')
  await shot('details')
  await button('Continue').click()
  await page.getByText('maple · lantern · river').waitFor()
  assert.equal(await page.evaluate(() => window.joinedWith.target.host), 'nightshift.example')
  await shot('phrase')
  await button('Finish setup').click()
  await button('Connect as @tommy').waitFor()
  assert.equal(await page.evaluate(() => window.connection), undefined)
  await shot('done')
  await button('Connect as @tommy').click()
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
  const request = await page.evaluate(() => window.connection)
  assert.equal(request.input.mode, 'linkedProfile')
  assert.equal(request.input.profileId, 'primary')
  assert.equal(request.expectedUserId, 'jules')
  assert.equal(await page.getByRole('region', { name: 'Voice controls' }).count(), 0)
  assert.deepEqual(problems, [])
})

test('guided pairing offers a backup if sync is unavailable and protects the recovery words', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4500)
  await page.addInitScript(connectRoom, { roomName, profileName: 'Tommy' })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    const available = [
      {
        id: 'night',
        name: 'Night Shift',
        target: { host: 'nightshift.example', port: 443, httpsPort: 443 },
      },
    ]
    let checks = 0
    bridge.invoke = async (command, args) => {
      if (command === 'sync_server_list')
        return { available: checks++ ? [] : available, profileName: 'Tommy' }
      if (command === 'save_profile_backup')
        return {
          filename: 'Tommy.sideband-backup',
          words: 'maple river linen field dawn echo cedar amber shore reed rain paper',
        }
      if (command === 'choose_sync_server' || command === 'pair_start')
        window.unexpectedSave = command
      return invoke(command, args)
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  const shot = async (name) => {
    if (process.env.PAIR_SHOT)
      await page.screenshot({ path: process.env.PAIR_SHOT + '/mac-' + name + '.png' })
  }
  await (await openDock(page)).click()
  await button('Profile and devices').click()
  await button('Manage Tommy').waitFor()
  await shot('settings')
  await button('Manage Tommy').click()
  await button('Add another computer').click()
  await button('Use this server').waitFor()
  await shot('sync')
  await button('Cancel').click()
  await button('Add another computer').click()
  await button('Use a backup file').click()
  await button('Save backup file').click()
  await button('I saved my key').waitFor()
  assert.equal(
    await page.getByRole('list', { name: 'Recovery words' }).getByRole('listitem').count(),
    12,
  )
  await shot('words')
  await page.keyboard.press('Escape')
  await button('Return to recovery words').click()
  await button('I saved my key').click()
  await button('Done').click()
  await button('Add another computer').waitFor()
  assert.equal(await page.evaluate(() => window.unexpectedSave), undefined)
})

test('first launch can restore a backup or return to the pairing instructions', async (t) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 600 } })
  t.after(() => page.close())
  page.setDefaultTimeout(4500)
  await page.addInitScript(connectRoom, { roomName, firstJoin: true })
  await page.goto('http://127.0.0.1:' + server.httpServer.address().port)
  await page.evaluate(() => {
    const bridge = window.__TAURI_INTERNALS__
    const invoke = bridge.invoke
    let restored = false
    bridge.invoke = async (command, args) => {
      if (command === 'choose_profile_backup')
        return { id: 'file', filename: 'Tommy.sideband-backup' }
      if (command === 'restore_profile_backup') {
        restored = true
        return 'Tommy'
      }
      if (command === 'local_profiles' && restored)
        return { profiles: [{ id: 'primary', name: 'Tommy' }] }
      return invoke(command, args)
    }
  })
  const button = (name) => page.getByRole('button', { name, exact: true })
  await button('I already use Sideband').click()
  await page.getByRole('dialog').getByRole('button', { name: 'Restore from backup' }).click()
  await button('Cancel').click()
  await button('Back').click()
  await button('Restore from backup').click()
  if (process.env.PAIR_SHOT)
    await page.screenshot({ path: process.env.PAIR_SHOT + '/win-restore.png' })
  assert.ok(await button('Restore profile').isDisabled())
  await button('Choose a backup file…').click()
  await page
    .getByLabel('Recovery words')
    .fill('maple river linen field dawn echo cedar amber shore reed rain paper')
  await button('Restore profile').click()
  await page.getByText('Tommy is ready on this computer').waitFor()
  await button('Go to Home').click()
  await page.getByRole('dialog').waitFor({ state: 'hidden' })
})
