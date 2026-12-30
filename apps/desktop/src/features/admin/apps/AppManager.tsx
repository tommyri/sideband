// Server administration → Apps, for Manage apps (#87). As drawn: "Apps page" in
// the FigCraft workspace.
import { useEffect, useRef, useState, type DragEvent } from 'react'
import type { AppRole } from '../../../lib/generated/AppRole'
import type { ServerApp } from '../../../lib/generated/ServerApp'
import type { ServerView } from '../../../lib/generated/ServerView'
import {
  appRoles,
  checkAppFile,
  deleteApp,
  installApp,
  removeApp,
  restoreApp,
  setAppAccess,
  updateApp,
  type Choices,
} from '../../apps/api'
import { readApp, type AppFile } from '../../apps/file'
import { putBeside } from '../../apps/installed'
import { useAppFile, useLiveApps, useServerApps } from '../../apps/live'
import { draftKey, readDraftText, updateDraft } from '../../chat/navigation'
import { appPage } from '../../channels/workspace'
import { AdminSurface } from '../../settings/AdminSurface'
import { useVoiceStore } from '../../voice/store'
import { closeSettings } from '../../settings/navigation'
import { useAdminChanges } from '../useAdminChanges'
import { interruption, useOutcome, useWrite } from '../useWrite'
import { AppCards } from './AppCards'
import { AppNotice, type Notice } from './AppNotice'
import { ManagePage, ReviewPage, UpdatePage } from './AppPages'
import { AskFirst } from './AskFirst'
import { appOf, codeOf, MAX_FILE, nameIn, whyNot } from './problems'
import { asksAnew, POSTS } from './powers'
import { choicesOf, sameChoices } from './words'
import '../../apps/app-view.css'
import './apps.css'

/** A file that the server found nothing wrong with. */
interface Chosen {
  text: string
  app: AppFile
}
type Page =
  | { kind: 'list'; from: string | null }
  | { kind: 'review'; file: Chosen; choices: Choices; trying: boolean }
  | { kind: 'manage'; id: string }
  | { kind: 'update'; id: string; file: Chosen }

/** `before` is what the server had, to tell afterwards whether it was done. */
type Change =
  | { kind: 'install'; name: string; choices: Choices; before: string[] }
  | { kind: 'access'; app: ServerApp; choices: Choices }
  | { kind: 'update'; app: ServerApp; version: string; posts: boolean }
  | { kind: 'remove' | 'restore' | 'delete'; app: ServerApp }

/** What is chosen here for an app. `base` is what it was then. */
interface Draft {
  choices: Choices
  base: Choices
  /** The server has it, but the new list isn't here yet. */
  saved: boolean
}

const dragsFile = (event: DragEvent) => event.dataTransfer.types.includes('Files')

export function AppManager({
  server,
  view,
  connected,
  close,
}: {
  server: string
  view: ServerView
  connected: boolean
  close: () => void
}) {
  const me = view.ownUserId
  useLiveApps(server, me)
  const { apps, current } = useServerApps(server)
  const { send, saving, lost, settle } = useWrite<Change>(connected)
  const [page, setPage] = useState<Page>({ kind: 'list', from: null })
  const [notice, setNotice] = useState<Notice | null>(null)
  const [drafts, setDrafts] = useState<Record<string, Draft>>({})
  const [known, setKnown] = useState<AppRole[]>([])
  const [asking, setAsking] = useState<{ kind: 'remove' | 'delete'; app: ServerApp } | null>(null)
  const [checking, setChecking] = useState(false)
  const [dropping, setDropping] = useState(false)
  const [said, setSaid] = useState('')
  const picker = useRef<HTMLInputElement>(null)
  const wantedFor = useRef<ServerApp | undefined>(undefined)
  const paused = !connected || !current || !!lost

  function readRoles() {
    appRoles(server).then(setKnown, (error: unknown) =>
      console.warn('Sideband couldn’t read the roles:', codeOf(error) || error),
    )
  }
  useAdminChanges(server, readRoles)
  useEffect(() => {
    if (connected) appRoles(server).then(setKnown, () => {})
  }, [server, connected])

  // A draft ends when the server has the same, or when its app is gone.
  const over = Object.entries(drafts).filter(([id, draft]) => {
    const settings = apps.find((app) => app.id === id)?.settings
    if (!settings) return current
    if (sameChoices(draft.choices, choicesOf(settings))) return true
    return draft.saved && !sameChoices(draft.base, choicesOf(settings))
  })
  if (over.length) {
    const kept = { ...drafts }
    for (const [id] of over) delete kept[id]
    setDrafts(kept)
  }
  const isEdited = (id: string) => !!drafts[id] && !drafts[id].saved

  const shownId = page.kind === 'manage' || page.kind === 'update' ? page.id : undefined
  const app = apps.find(({ id }) => id === shownId)
  const file = useAppFile(app)
  // Someone else removed it, or it was removed here.
  if (shownId && current && app?.settings?.removedAt !== null) {
    setPage({ kind: 'list', from: '' })
    setAsking(null)
  }

  const postsStay = ({ settings }: ServerApp) => {
    const channel = channels.find(({ id }) => id === settings?.postChannel)
    return channel ? ` Its posts in #${channel.name} stay.` : ''
  }
  const channels = view.channels.filter(({ kind }) => kind === 2)
  const [general] = channels
  const nameOf = (id: string) => {
    if (id === me) return 'you'
    const member = view.members.find((one) => one.id === id)
    return member && !member.deleted ? member.displayName || member.username : 'someone who left'
  }
  const go = (next: Page) => {
    setNotice(null)
    setPage(next)
  }
  const back = () => {
    if (page.kind === 'review' && page.trying) go({ ...page, trying: false })
    else if (page.kind === 'update') go({ kind: 'manage', id: page.id })
    else go({ kind: 'list', from: shownId ?? '' })
  }

  /** What to show when the server has made a change. */
  function done(change: Change) {
    if (change.kind === 'install') {
      const { name } = change
      const { roles } = change.choices
      setPage({ kind: 'list', from: '' })
      setNotice({
        good: true,
        title: `${name} is installed`,
        text:
          roles === null
            ? 'Everyone can find it below the channels.'
            : 'Those you chose can find it below the channels.',
        ...(roles === null && { tell: name }),
      })
      return
    }
    const { id, name } = change.app
    if (change.kind === 'access') {
      setDrafts((all) => (all[id] ? { ...all, [id]: { ...all[id], saved: true } } : all))
      setNotice(null)
      setSaid('Saved')
    } else if (change.kind === 'update') {
      setPage({ kind: 'manage', id })
      setNotice({
        good: true,
        title: `${name} is updated`,
        text: `Everyone who can use it gets version ${change.version}.${
          change.posts ? ' It can post in a channel now. Choose one below.' : ''
        }`,
      })
    } else {
      setPage({ kind: 'list', from: change.kind === 'restore' ? id : '' })
      setNotice(
        change.kind === 'restore'
          ? { good: true, title: `${name} is back`, text: 'Everything that was in it is too.' }
          : null,
      )
      if (change.kind === 'remove') setSaid(`${name} is removed`)
      if (change.kind === 'delete') setSaid(`${name} is deleted`)
    }
  }

  function failed(change: Change, text: string) {
    const name = change.kind === 'install' ? change.name : change.app.name
    const what = {
      install: 'wasn’t installed',
      access: 'wasn’t changed',
      update: 'wasn’t updated',
      remove: 'wasn’t removed',
      restore: 'wasn’t brought back',
      delete: 'wasn’t deleted',
    }[change.kind]
    setNotice({ good: false, title: `${name} ${what}`, text })
  }

  async function run(change: Change, request: () => Promise<unknown>) {
    if (saving || paused) return
    setNotice(null)
    setSaid('')
    try {
      if (await send(change, request)) done(change)
    } catch (error) {
      failed(
        change,
        change.kind === 'access' && codeOf(error) === 'conflict'
          ? 'Someone changed this app just now. Check it and save again.'
          : whyNot(error),
      )
    }
  }

  useOutcome(lost, connected && current, (change) => {
    settle()
    const now = change.kind !== 'install' && apps.find(({ id }) => id === change.app.id)
    const settings = now ? now.settings : undefined
    const worked = {
      install: () =>
        change.kind === 'install' &&
        apps.some(
          ({ id, name, installedBy }) =>
            name === change.name && installedBy === me && !change.before.includes(id),
        ),
      access: () =>
        change.kind === 'access' && !!settings && sameChoices(choicesOf(settings), change.choices),
      update: () => change.kind === 'update' && !!now && now.hash !== change.app.hash,
      remove: () => !settings || settings.removedAt !== null,
      restore: () => settings?.removedAt === null,
      delete: () => !now,
    }[change.kind]()
    if (worked) done(change)
    else failed(change, 'The connection dropped before the server got it. Try again.')
  })

  async function read(from: File, target?: ServerApp) {
    if (checking || saving || paused) return
    setNotice(null)
    setSaid('')
    setChecking(true)
    let text = ''
    try {
      // Reading a film would take a while, and it isn't an app anyway.
      if (from.size > MAX_FILE) throw { code: 'app_too_large' }
      text = await from.text()
      try {
        await checkAppFile(server, target?.id ?? null, text)
      } catch (error) {
        const here = apps.find(({ id }) => id === appOf(error))
        if (codeOf(error) !== 'app_installed' || target || !here) throw error
        // They want the new version of an app that is here.
        target = here
        await checkAppFile(server, target.id, text)
      }
      const chosen = { text, app: readApp(text) }
      setPage(
        target
          ? { kind: 'update', id: target.id, file: chosen }
          : {
              kind: 'review',
              file: chosen,
              choices: {
                roles: null,
                channel: chosen.app.rules.post ? (general?.id ?? null) : null,
              },
              trying: false,
            },
      )
    } catch (error) {
      setNotice({
        good: false,
        title: target
          ? `${target.name} wasn’t updated`
          : `${nameIn(text, from.name)} wasn’t installed`,
        text: whyNot(error),
      })
    } finally {
      setChecking(false)
    }
  }
  const pick = (target?: ServerApp) => {
    wantedFor.current = target
    picker.current!.click()
  }
  const takesFile =
    !paused &&
    !saving &&
    !checking &&
    !asking &&
    (page.kind === 'list' || (page.kind === 'manage' && !isEdited(page.id)))

  /** Shows what is behind. This page can be open on top of Settings. */
  function leave() {
    close()
    closeSettings()
  }

  function open({ id, places }: ServerApp) {
    const { select, selected } = useVoiceStore.getState()
    if (places.includes('room')) select(server, appPage(id))
    else {
      putBeside(server, me, id)
      const texts = view.channels.filter(({ kind }) => kind === 2)
      if (texts[0] && !texts.some((channel) => channel.id === selected[server]))
        select(server, texts[0].id)
    }
    leave()
  }

  /** Writes the message, but leaves sending it to them. */
  function tell(name: string) {
    if (!general) return
    const key = draftKey(server, me, general.id)
    const before = readDraftText(key)
    const text = `${name} is here! You’ll find it below the channels.`
    updateDraft(key, { text: before ? `${before}\n${text}` : text })
    useVoiceStore.getState().select(server, general.id)
    leave()
  }

  const says = lost
    ? { good: false, title: 'Waiting for the server', text: interruption(connected) }
    : notice
  const shownNotice = says && (
    <AppNotice notice={says}>
      {says.tell && general && (
        <button type="button" className="button secondary" onClick={() => tell(says.tell!)}>
          Tell #{general.name}
        </button>
      )}
    </AppNotice>
  )
  const shared = { known, channels, busy: saving, paused, notice: shownNotice, back }

  let content
  if (page.kind === 'review') {
    const { file: chosen, choices } = page
    const { name } = chosen.app
    content = (
      <ReviewPage
        {...shared}
        app={chosen.app}
        trying={page.trying}
        setTrying={(trying) => go({ ...page, trying })}
        choices={choices}
        choose={(choices) => setPage({ ...page, choices })}
        install={() =>
          void run({ kind: 'install', name, choices, before: apps.map(({ id }) => id) }, () =>
            installApp(server, chosen.text, choices),
          )
        }
      />
    )
  } else if (page.kind === 'manage' && app?.settings) {
    const settings = app.settings
    const draft = drafts[app.id]
    const choices = draft?.choices ?? choicesOf(settings)
    const changedMeanwhile =
      draft && !draft.saved && !says && !sameChoices(draft.base, choicesOf(settings))
    content = (
      <ManagePage
        key={app.id}
        {...shared}
        {...(changedMeanwhile && {
          notice: (
            <AppNotice
              notice={{
                good: false,
                title: 'Someone else changed this app',
                text: 'If you save, it will be as you chose here instead.',
              }}
            />
          ),
        })}
        {...{ app, file, choices, checking }}
        addedBy={nameOf(app.installedBy)}
        edited={isEdited(app.id)}
        choose={(choices) => {
          setNotice(null)
          setSaid('')
          setDrafts({
            ...drafts,
            [app.id]: { choices, base: draft?.base ?? choicesOf(settings), saved: false },
          })
        }}
        reset={() => {
          setNotice(null)
          setDrafts(Object.fromEntries(Object.entries(drafts).filter(([id]) => id !== app.id)))
        }}
        save={() =>
          void run({ kind: 'access', app, choices }, () =>
            setAppAccess(server, app.id, settings.revision, choices),
          )
        }
        open={() => open(app)}
        update={() => pick(app)}
        remove={() => setAsking({ kind: 'remove', app })}
      />
    )
  } else if (page.kind === 'update' && app?.settings) {
    const settings = app.settings
    const chosen = page.file
    const posts =
      !!file && asksAnew(file.rules, chosen.app.rules).some(({ title }) => title === POSTS)
    content = (
      <UpdatePage
        {...shared}
        {...{ app, old: file }}
        file={chosen.app}
        update={() =>
          void run({ kind: 'update', app, version: chosen.app.version, posts }, () =>
            updateApp(server, app.id, settings.revision, chosen.text),
          )
        }
      />
    )
  } else if (page.kind === 'list' && (current || apps.length > 0)) {
    content = (
      <AppCards
        {...{ server, apps, nameOf, open }}
        roles={known}
        channels={channels}
        edited={isEdited}
        paused={paused || saving || checking}
        choose={() => pick()}
        from={page.from}
        notice={shownNotice}
        manage={({ id }) => go({ kind: 'manage', id })}
        restore={(app) => void run({ kind: 'restore', app }, () => restoreApp(server, app.id))}
        erase={(app) => setAsking({ kind: 'delete', app })}
      />
    )
  } else content = <p role="status">Loading apps…</p>

  return (
    <AdminSurface
      title="Apps"
      className="app-manager"
      busy={saving}
      dirty={Object.keys(drafts).some(isEdited)}
      waiting={!connected || !current}
      close={close}
      onEscape={page.kind === 'list' || saving ? undefined : back}
    >
      <div
        className="app-manager-page"
        data-page={page.kind === 'review' && page.trying ? 'try' : page.kind}
        data-dropping={(dropping && takesFile) || undefined}
        onDragOver={(event) => {
          if (!dragsFile(event)) return
          event.preventDefault()
          event.dataTransfer.dropEffect = takesFile ? 'copy' : 'none'
          setDropping(true)
        }}
        onDragLeave={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDropping(false)
        }}
        onDrop={(event) => {
          if (!dragsFile(event)) return
          event.preventDefault()
          setDropping(false)
          const dropped = event.dataTransfer.files[0]
          if (dropped && takesFile) void read(dropped, page.kind === 'manage' ? app : undefined)
        }}
      >
        {content}
      </div>
      <input
        ref={picker}
        type="file"
        accept=".sideband"
        hidden
        aria-label="App file"
        onChange={({ currentTarget }) => {
          const chosen = currentTarget.files?.[0]
          // So that the same file can be chosen again after it was mended.
          currentTarget.value = ''
          if (chosen) void read(chosen, wantedFor.current)
        }}
      />
      <p className="sr-only" role="status">
        {checking ? 'Checking the file…' : said}
      </p>
      {asking && (
        <AskFirst
          {...(asking.kind === 'remove'
            ? {
                title: `Remove ${asking.app.name}?`,
                text: 'Its room disappears for everyone now. You can bring it back with everything in it for 7 days.',
                after: `After that it’s deleted for good.${postsStay(asking.app)}`,
                go: `Remove ${asking.app.name}`,
              }
            : {
                title: `Delete ${asking.app.name} now?`,
                text: 'Everything members have added in it is deleted too.',
                after: 'Nobody can bring it back after this.',
                go: 'Delete for good',
              })}
          keep={`Keep ${asking.app.name}`}
          cancel={() => setAsking(null)}
          accept={() => {
            const { kind, app } = asking
            setAsking(null)
            void run({ kind, app }, () =>
              kind === 'remove' ? removeApp(server, app.id) : deleteApp(server, app.id),
            )
          }}
        />
      )}
    </AdminSurface>
  )
}
