import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'
import { ArrowLeft, ChevronDown, ChevronLeft, ChevronRight, Settings } from 'lucide-react'
import { ActionMenu } from '../../components/ActionMenu'
import type { LocalProfile } from '../../lib/generated/LocalProfile'
import type { StatsPage } from '../../lib/generated/StatsPage'
import { useAppStore } from '../../store/app-store'
import { localProfiles } from '../profile/managementApi'
import { ProfileImage } from '../profile/ProfileImage'
import { openSettings, useSettings } from '../settings/navigation'
import { statsPage, statsSettings } from './api'
import { DarkNight, NightSky } from './NightSky'
import { Chat, ChatOnly, Moments, People, Streams, Talking, Week } from './StatsSections'
import { least, useDateWords } from './words'
import { returnFromStats } from './returning'
import { ReviewOfYear } from './review/ReviewRow'
import '../home/home.css'
import './stats-screen.css'

/** Below this the layout is the compact one, like on Home. */
const WIDE = 1100

/** Profiles with stats, or the one in use when none has any. */
async function profilesWithStats(): Promise<LocalProfile[]> {
  const { profiles } = await localProfiles()
  const empty = await Promise.all(
    profiles.map(({ id }) =>
      statsSettings(id).then(
        (settings) => settings.empty,
        () => false,
      ),
    ),
  )
  const used = new Set(useAppStore.getState().servers.map((s) => s.connectedProfileId))
  const sorted = [...profiles].sort((a, b) => Number(used.has(b.id)) - Number(used.has(a.id)))
  const withStats = sorted.filter((p) => !empty[profiles.indexOf(p)])
  return withStats.length ? withStats : sorted.slice(0, 1)
}

const nothing: StatsPage = {
  recording: true,
  missed: false,
  months: [],
  period: null,
  summary: null,
  voiceFrom: null,
  textFrom: null,
}

/** Looks for the profiles with stats first, unless they are `known`. */
async function read(profile: string | null, period: string | null, known: boolean) {
  const profiles = known ? undefined : await profilesWithStats()
  const kept = !profiles || profiles.some((p) => p.id === profile)
  const profileId = kept ? profile : (profiles[0]?.id ?? null)
  return { profiles, profileId, page: profileId ? await statsPage(profileId, period) : nothing }
}

function useCompact() {
  const ref = useRef<HTMLElement>(null)
  const [compact, setCompact] = useState(false)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el || typeof ResizeObserver === 'undefined') return
    const measure = () => setCompact(el.clientWidth < WIDE)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    return () => observer.disconnect()
  }, [])
  return [ref, compact] as const
}

const yearOf = (period: string) => period.slice(0, 4)

/** The months or years before and after the one on screen. */
function neighbours({ months, period }: StatsPage) {
  if (!period) return {}
  const all = period.length === 4 ? [...new Set(months.map(yearOf))] : months
  const at = all.indexOf(period)
  return { previous: all[at - 1], next: all[at + 1] }
}

function Notice({
  text,
  alert,
  action,
  onAction,
}: {
  text: string
  alert?: boolean
  action: string
  onAction: () => void
}) {
  return (
    <div className="stats-notice-row" role={alert ? 'alert' : undefined}>
      <p data-alert={alert}>{text}</p>
      <button className="button" onClick={onAction}>
        {action}
      </button>
    </div>
  )
}

function Report({
  page,
  profileId,
  compact,
}: {
  page: StatsPage
  profileId: string
  compact: boolean
}) {
  const words = useDateWords()
  const { summary, period, voiceFrom, textFrom } = page
  if (!summary || !period) return null
  const voice = summary.friends >= least
  const from = [
    voiceFrom && `Voice is counted from ${words.full(voiceFrom)}`,
    textFrom
      ? `messages from ${words.full(textFrom)}`
      : 'messages from when you joined each server',
  ].filter(Boolean)
  return (
    <>
      <NightSky summary={summary} period={period} voiceFrom={voiceFrom} compact={compact} />
      {voice ? (
        <>
          <div className="stats-columns">
            <People key={profileId + period} people={summary.people} />
            <div>
              <Week week={summary.week} voice />
              <Talking talked={summary.talked} heard={summary.heard} />
            </div>
          </div>
          <Moments summary={summary} />
          <Chat summary={summary} profileId={profileId} />
          <Streams summary={summary} />
          <p className="stats-from">{from.join(', and ')}.</p>
        </>
      ) : (
        <div className="stats-columns">
          <Week week={summary.week} voice={false} />
          <ChatOnly summary={summary} profileId={profileId} />
        </div>
      )}
    </>
  )
}

/** Your stats, in place of Home: one month or year across all servers. */
export function StatsScreen() {
  const words = useDateWords()
  const [screen, compact] = useCompact()
  const heading = useRef<HTMLHeadingElement>(null)
  const [profiles, setProfiles] = useState<LocalProfile[]>([])
  const [profileId, setProfileId] = useState<string | null>(null)
  const [page, setPage] = useState<StatsPage | null>(null)
  const [failed, setFailed] = useState(false)
  // The month to go back to from its year.
  const [month, setMonth] = useState<string | null>(null)
  const latest = useRef(0)

  const load = useCallback((profile: string | null, period: string | null, known = !!profile) => {
    const request = ++latest.current
    return read(profile, period, known).then(
      ({ page, ...from }) => {
        if (request !== latest.current) return
        if (from.profiles) setProfiles(from.profiles)
        setProfileId(from.profileId)
        setPage(page)
        setFailed(false)
        if (page.period && page.period.length > 4) setMonth(page.period)
      },
      () => {
        if (request === latest.current) setFailed(true)
      },
    )
  }, [])
  useEffect(() => {
    heading.current?.focus({ preventScroll: true })
    const at = useAppStore.getState().statsAt
    void load(at?.profileId ?? null, at?.period ?? null, false)
  }, [load])
  // Recording can have been turned off, or stats deleted, in Settings.
  const settingsOpen = useSettings((s) => !!s.route)
  const wasOpen = useRef(settingsOpen)
  useEffect(() => {
    if (wasOpen.current && !settingsOpen) void load(profileId, page?.period ?? null, false)
    wasOpen.current = settingsOpen
    // Only when Settings closes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settingsOpen])

  const { previous, next } = page ? neighbours(page) : {}
  const period = page?.period
  const year = period?.length === 4
  const show = (wanted: string | undefined) => {
    if (wanted) void load(profileId, wanted)
  }
  function showMonth() {
    if (!page || !period || !year) return
    const inYear = page.months.filter((m) => yearOf(m) === period)
    show(month && inYear.includes(month) ? month : inYear.at(-1))
  }
  function leave() {
    returnFromStats()
    useAppStore.getState().selectServer(null)
  }
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return
    if (event.shiftKey || document.querySelector('dialog[open], [role="menu"]')) return
    if (event.target instanceof Element && event.target.closest('input, textarea, select')) return
    if (event.key === 'Escape') leave()
    else if (event.key === 'ArrowLeft') show(previous)
    else if (event.key === 'ArrowRight') show(next)
    else return
    event.preventDefault()
  })
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKey(event)
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])

  const settings = () => openSettings('privacy', { focusStats: true })
  const profile = profiles.find((p) => p.id === profileId)
  const title =
    period &&
    (year
      ? period
      : compact
        ? `${words.shortMonth(period)} ${yearOf(period)}`
        : words.monthYear(period))
  return (
    <main className="server-directory stats-screen" ref={screen}>
      <header className="home-toolbar">
        <div>
          <button onClick={leave}>
            <ArrowLeft size={18} />
            Home
          </button>
          <button onClick={settings}>
            <Settings size={18} />
            Stats settings
          </button>
        </div>
      </header>
      <div className="home-content">
        <header className="home-heading">
          <button className="stats-back" aria-label="Home" title="Home" onClick={leave}>
            <ArrowLeft size={18} />
          </button>
          <div>
            <h1 ref={heading} tabIndex={-1}>
              Your stats
            </h1>
            <p>Across all your servers. Only you can see this.</p>
          </div>
          <div className="stats-controls">
            {profile && profiles.length > 1 && (
              <ActionMenu
                className="stats-profile"
                label={`Profile: ${profile.name}`}
                actions={profiles.map((p) => ({
                  label: p.name,
                  icon: <ProfileImage name={p.name} photo={p.photo} />,
                  onSelect: () => {
                    setProfileId(p.id)
                    void load(p.id, period ?? null)
                  },
                }))}
              >
                <ProfileImage name={profile.name} photo={profile.photo} />
                <span>{profile.name}</span>
                <ChevronDown size={16} />
              </ActionMenu>
            )}
            {title && (
              <>
                <div className="stats-period" role="group" aria-label="Period">
                  <button
                    aria-label={year ? 'Previous year' : 'Previous month'}
                    aria-disabled={!previous}
                    onClick={() => show(previous)}
                  >
                    <ChevronLeft size={18} />
                  </button>
                  <strong aria-live="polite">{title}</strong>
                  <button
                    aria-label={year ? 'Next year' : 'Next month'}
                    aria-disabled={!next}
                    onClick={() => show(next)}
                  >
                    <ChevronRight size={18} />
                  </button>
                </div>
                <div className="stats-length" role="group" aria-label="Month or year">
                  <button aria-pressed={!year} onClick={showMonth}>
                    Month
                  </button>
                  <button
                    aria-pressed={year}
                    onClick={() => !year && period && show(yearOf(period))}
                  >
                    Year
                  </button>
                </div>
              </>
            )}
          </div>
        </header>
        {page && !page.recording && (
          <Notice
            text="Recording is off. Nothing new is added."
            action="Open settings"
            onAction={settings}
          />
        )}
        {(failed || page?.missed) && (
          <Notice
            alert
            text={
              failed
                ? 'Couldn’t read your stats.'
                : 'Couldn’t read some of your stats. These numbers may be too low.'
            }
            action="Try again"
            onAction={() => void load(profileId, period ?? null)}
          />
        )}
        {profile && year && (
          <ReviewOfYear key={`${profile.id} ${period}`} profile={profile} year={period} />
        )}
        {page && profileId && <Report page={page} profileId={profileId} compact={compact} />}
        {page && !page.summary && !failed && <DarkNight back={leave} />}
      </div>
    </main>
  )
}
