// A form in an app (#246), over the app's own page. Sideband draws it and keeps
// what is typed until it's shared. The approved screens are "Sealed data in apps ·
// #243" in the FigCraft workspace.
import { ChevronRight, Lock, Plus, X } from 'lucide-react'
import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { AppRoundView } from '../../lib/generated/AppRoundView'
import { useTime } from '../display/time'
import { useAdminDialog } from '../settings/adminSection'
import { ParticipantAvatar } from '../channels/ParticipantAvatar'
import type { Data, Raw } from './check'
import type { Field, Rules } from './file'
import {
  asText,
  labelOf,
  MAX_ROWS,
  newRow,
  randomId,
  readFound,
  readTyped,
  readVerdict,
  startsWith,
  type Form,
  type Row,
  type Typed,
  type Verdict,
} from './forms'
import { PictureStrip } from './PictureStrip'
import { usePictures, type Picture } from './pictures'
import { usePeople, useEveryone } from './people'
import { sealOf } from './seal'
import './app-form.css'

/** How long someone has to stop typing before the app looks at it. */
const PAUSE_MS = 150

/** What is typed stays until it's shared or Sideband closes, also when the form is closed. */
const drafts = new Map<string, Draft>()
interface Draft {
  typed: Typed
  pictures: Picture[]
  /** What the app wants to know about the pictures in its check. */
  kept: Data
}

type State = 'typing' | 'sending' | 'closed'
/** Why it wasn't shared. `lost` means that nobody knows whether it was. */
interface Failed {
  says: string
  lost: boolean
}

const codeOf = (error: unknown) =>
  error && typeof error === 'object' && 'code' in error ? error.code : ''
const NO_ANSWER = ['timeout', 'disconnected', 'client']

function whyNot(error: unknown, adds: boolean): Failed {
  const start = adds ? 'Not shared.' : 'Not saved.'
  const code = String(codeOf(error))
  const words =
    error && typeof error === 'object' && 'message' in error ? String(error.message) : ''
  if (!words || NO_ANSWER.includes(code))
    return { says: `${start} The server didn’t answer.`, lost: true }
  return {
    says: `${start} ${words[0]!.toUpperCase()}${words.slice(1).replace(/\.?$/, '.')}`,
    lost: false,
  }
}

export interface AppFormProps {
  server: string
  app: string
  /** Tells this form from others, for what was typed. */
  place: string
  form: Form
  rules: Rules
  /** The entry it changes. */
  entry?: string
  /** What the app shows now. */
  data: Raw
  /** What the app calls the round, when it says so. */
  roundName: string
  offline: boolean
  check: (item: Raw, kept: Data) => Promise<Data>
  read: (pictures: Data) => Promise<Data>
  save: (changes: Data, id?: string) => Promise<void>
  /** Shows the round that closed. */
  see?: (day: string) => void
  close: () => void
}

interface ListData {
  all: (Raw & { id: string; by: string })[]
  mine: (Raw & { id: string })[]
  who: string[] | null
}

export function AppForm(props: AppFormProps) {
  const { server, app, place, form, entry, data, offline, check, read, save, see, close } = props
  const { asks, adds, rules } = form
  const list = data[form.list] as unknown as ListData
  const inRounds = !!props.rules.round && rules.lasts !== 'always'
  const roundNow = (inRounds ? (data.round ?? null) : null) as AppRoundView | null
  // The round it was opened in. What is typed never goes into another one.
  const [round] = useState(roundNow)
  const [roundName] = useState(props.roundName)
  const draft = JSON.stringify([place, round?.day, form.list, form.title, entry])
  const [start] = useState<Draft>(
    () =>
      drafts.get(draft) ?? {
        typed: startsWith(
          asks,
          entry ? list.all.concat(list.mine as ListData['all']).find(({ id }) => id === entry) : {},
        ),
        pictures: [],
        kept: null,
      },
  )
  const [typed, setTyped] = useState(start.typed)
  const [kept, setKept] = useState(start.kept)
  /** Everything as it is now, also for what was waiting for an answer. */
  const latest = () => drafts.get(draft) ?? start
  const keep = (part: Partial<Draft>) => drafts.set(draft, { ...latest(), ...part })
  const [byHand, setByHand] = useState(!form.pictures || !!entry)
  const [found, setFound] = useState<{ says: string; bad: boolean; good?: boolean }>({
    says: '',
    bad: false,
  })
  // The same each time it's sent, so that it can't be added twice.
  const [id] = useState(randomId)
  const [state, setState] = useState<State>('typing')
  const [failed, setFailed] = useState<Failed | null>(null)
  /** The fields someone has left, or everything after a first try to share. */
  const [left, setLeft] = useState<ReadonlySet<string> | 'all'>(new Set())
  const [verdict, setVerdict] = useState<{ of: Typed; says: Verdict } | null>(null)
  const [who, setWho] = useState(false)
  const [now] = useState(() => Date.now())
  const time = useTime()
  const dialog = useAdminDialog()
  const names = useId()

  const { item, problems } = useMemo(() => readTyped(asks, typed), [asks, typed])
  const complete = !problems.length
  useEffect(() => {
    if (!complete || !form.checks) return
    let wanted = true
    const timer = setTimeout(() => {
      check(item, kept)
        .then(readVerdict)
        .catch((error: unknown) => {
          console.warn('A form couldn’t be checked:', error)
          return null
        })
        .then((says) => wanted && setVerdict({ of: typed, says }))
    }, PAUSE_MS)
    return () => {
      wanted = false
      clearTimeout(timer)
    }
    // The app looks again when something is typed, not when others share.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [typed, kept, complete, form.checks])

  const others = useOthers(server, list.who)
  const seal = sealOf({
    rules,
    round,
    app,
    added: others && others.map(({ name }) => name),
    changing: !adds || !!entry,
    weekly: props.rules.round?.every === 'week',
    now,
    time,
  })

  const done = () => {
    latest().pictures.forEach(({ url }) => URL.revokeObjectURL(url))
    drafts.delete(draft)
    close()
  }
  // The answer got lost, but it is there.
  const arrived = !entry && failed?.lost && list.mine.some((own) => own.id === id)
  const over = !!round && roundNow?.day !== round.day
  useEffect(() => {
    if (arrived) done()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [arrived])

  const change = (to: Typed) => {
    setTyped(to)
    setFailed(null)
    setFound({ says: '', bad: false })
    keep({ typed: to })
  }
  const pictures = usePictures(start.pictures, {
    keep: (pictures) => keep({ pictures }),
    tell: (says) => setFound({ says, bad: !!says }),
    hand: async (pictures, adds) => {
      const none = Array.isArray(pictures) && !pictures.length
      let next
      try {
        next = readFound(none ? null : await read(pictures), asks, latest().typed)
      } catch (error) {
        console.warn('A form couldn’t read the pictures:', error)
        return setFound({ says: 'The app couldn’t use the pictures.', bad: true })
      }
      // What someone corrected stays when they take a picture away.
      if (adds && !next.bad) change(next.typed)
      setKept(next.kept)
      keep({ kept: next.kept })
      setFound(next)
    },
  })
  const problem = problems.find(({ at, empty }) => left === 'all' || (!empty && left.has(at)))
  const said = verdict?.of === typed ? verdict.says : null

  const share = async () => {
    if (state === 'sending' || offline || pictures.reading) return
    if (problems.length) {
      setLeft('all')
      const { at } = problems[0]!
      dialog.current?.querySelector<HTMLElement>(`[data-at="${at}"]`)?.focus()
      return
    }
    setState('sending')
    setFailed(null)
    try {
      if (form.checks) {
        // Not what it said a moment ago: that may be about something else.
        const says = await check(item, kept)
          .then(readVerdict)
          .catch(() => null)
        setVerdict({ of: typed, says })
        if (says && !says.good) return setState('typing')
      }
      if (entry) await save([{ change: form.list, id: entry, to: item }])
      else await save([{ add: form.list, item }], id)
      done()
    } catch (error) {
      const closed =
        codeOf(error) === 'conflict' && /round has closed/.test(whyNot(error, adds).says)
      setFailed(closed ? null : whyNot(error, adds && !entry))
      setState(closed ? 'closed' : 'typing')
    }
  }

  const cancel = (event: { preventDefault(): void; stopPropagation(): void }) => {
    event.preventDefault()
    event.stopPropagation()
    if (who) setWho(false)
    else close()
  }

  const title = entry ? form.fix : form.title
  // Sending may still have worked, and then there is nothing to say.
  if (state === 'closed' || (over && state === 'typing'))
    return (
      <dialog
        ref={dialog}
        className="app-form"
        data-closed
        aria-labelledby={`${names}title`}
        onCancel={cancel}
      >
        <Closed
          title={`${names}title`}
          name={roundName}
          one={rules.one ?? 'entry'}
          at={time.clock.format(round!.closes)}
          text={asText(asks, typed)}
          changing={!!entry}
          lost={!!failed?.lost}
          see={see && (() => (close(), see(round!.day)))}
          close={close}
        />
      </dialog>
    )

  const status = problem
    ? { says: problem.says, bad: true }
    : failed
      ? { says: failed.says, bad: true }
      : offline
        ? { says: 'You’re offline. What you typed stays here.', bad: false }
        : pictures.reading
          ? { says: 'Reading…', bad: false }
          : found.says && (found.bad || !said)
            ? found
            : said
              ? { says: said.says, bad: !said.good, good: said.good }
              : null
  const set = (name: string, value: Typed[string]) => change({ ...typed, [name]: value })
  const leave = (at: string) => setLeft((old) => (old === 'all' ? old : new Set(old).add(at)))
  const wrong = (at: string) => problem?.at === at
  const entries = (field: Field) =>
    (data[field.list ?? ''] as unknown as ListData | undefined)?.all ?? []
  const input = (
    field: Field,
    at: string,
    value: string | boolean,
    set: (to: string | boolean) => void,
    name?: string,
  ) => (
    <FieldInput
      {...{ field, at, value, set, server, name }}
      wrong={wrong(at)}
      status={`${names}status`}
      entries={entries(field)}
      leave={() => leave(at)}
    />
  )
  return (
    <dialog ref={dialog} className="app-form" aria-labelledby={`${names}title`} onCancel={cancel}>
      <form
        noValidate
        onSubmit={(event) => {
          event.preventDefault()
          void share()
        }}
      >
        <header>
          <div>
            <h2 id={`${names}title`}>{title}</h2>
            {(byHand ? form.says : form.pictures) && <p>{byHand ? form.says : form.pictures}</p>}
          </div>
          <CloseButton close={close} />
        </header>
        <div
          className="app-form-body"
          data-rows={asks.some(([, field]) => field.rows !== undefined) || undefined}
        >
          <div className="app-form-fields">
            {!byHand && <PictureStrip {...pictures} add={(files) => void pictures.add(files)} />}
            {asks.map(([name, field]) =>
              field.rows === undefined ? (
                <label
                  key={name}
                  data-wide={field.lines || undefined}
                  data-switch={field.yes !== undefined || undefined}
                >
                  <span>
                    {labelOf(field)}
                    {field.optional && <small> (optional)</small>}
                  </span>
                  {input(field, name, typed[name] as string | boolean, (to) => set(name, to))}
                </label>
              ) : (
                <Rows
                  key={name}
                  field={field}
                  rows={typed[name] as Row[]}
                  set={(rows) => set(name, rows)}
                  draw={(inner, key, at, value, to, label) =>
                    input(inner, `${name}.${at}.${key}`, value, to, label)
                  }
                />
              ),
            )}
          </div>
          <p
            className="app-form-status"
            id={`${names}status`}
            role="status"
            data-tone={status?.bad ? 'bad' : status?.good ? 'good' : undefined}
          >
            {status?.says}
          </p>
        </div>
        <div className="app-form-seal">
          {who && seal.steps && (
            <WhoCanSee
              {...{ server, others }}
              one={rules.one ?? 'entry'}
              steps={seal.steps}
              close={() => setWho(false)}
            />
          )}
          {seal.steps ? (
            <button type="button" aria-expanded={who} onClick={() => setWho(!who)}>
              <Lock size={20} aria-hidden="true" />
              <SealWords {...seal} />
              <ChevronRight size={18} aria-hidden="true" />
            </button>
          ) : (
            <div>
              <SealWords {...seal} />
            </div>
          )}
        </div>
        <footer>
          {form.pictures && (
            <button type="button" className="app-form-more" onClick={() => setByHand(!byHand)}>
              {byHand ? 'Paste pictures instead' : 'Enter it by hand'}
            </button>
          )}
          <button type="button" className="app-button" onClick={close}>
            Cancel
          </button>
          <button
            type="submit"
            className="app-button"
            data-main
            aria-disabled={offline || state === 'sending' || pictures.reading || undefined}
          >
            {state === 'sending'
              ? 'Sending…'
              : failed
                ? 'Try again'
                : entry
                  ? 'Save changes'
                  : form.send}
          </button>
        </footer>
      </form>
    </dialog>
  )
}

const SealWords = ({ first, second }: { first: string; second: string }) => (
  <span>
    <strong>{first}</strong>
    <small>{second}</small>
  </span>
)

const CloseButton = ({ close }: { close: () => void }) => (
  <button type="button" className="app-form-close" aria-label="Close" onClick={close}>
    <X size={18} aria-hidden="true" />
  </button>
)

/** Those who have added theirs, without yourself. */
function useOthers(server: string, who: string[] | null) {
  const people = usePeople(
    server,
    useMemo(() => (who ?? []).map((user) => ({ key: user, user, known: '' })), [who]),
  )
  return (
    who && [...people].filter(([, { you }]) => !you).map(([user, person]) => ({ user, ...person }))
  )
}

function WhoCanSee({
  server,
  one,
  steps,
  others,
  close,
}: {
  server: string
  one: string
  steps: { when: string; who: string; detail: string }[]
  others: ReturnType<typeof useOthers>
  close: () => void
}) {
  return (
    <section className="app-form-who" aria-label={`Who can see your ${one}`}>
      <h3>Who can see your {one}</h3>
      <CloseButton close={close} />
      <dl>
        {steps.map(({ when, who, detail }, at) => (
          <div key={when}>
            <dt>{when}</dt>
            <dd>
              <strong>{who}</strong>
              <small>{detail}</small>
            </dd>
            {at === 0 && (
              <span aria-hidden="true">
                {others
                  ?.slice(0, 5)
                  .map(
                    ({ user, name, member }) =>
                      member && (
                        <ParticipantAvatar
                          key={user}
                          server={server}
                          user={user}
                          name={name}
                          avatar={member.avatar}
                        />
                      ),
                  )}
              </span>
            )}
          </div>
        ))}
      </dl>
      <p>Until then, moderators and the server’s owner can’t open it in Sideband either.</p>
    </section>
  )
}

function FieldInput({
  field,
  at,
  value,
  set,
  wrong,
  status,
  server,
  entries,
  leave,
  name,
}: {
  field: Field
  at: string
  value: string | boolean
  set: (to: string | boolean) => void
  wrong: boolean
  status: string
  server: string
  entries: Raw[]
  leave: () => void
  /** Only when no label stands beside it. */
  name?: string
}) {
  const members = useEveryone(server)
  const shared = {
    'data-at': at,
    'aria-label': name,
    'aria-invalid': wrong || undefined,
    'aria-describedby': wrong ? status : undefined,
    onBlur: leave,
  }
  if (typeof value === 'boolean')
    return (
      <input type="checkbox" {...shared} checked={value} onChange={(e) => set(e.target.checked)} />
    )
  const text = { ...shared, value, dir: 'auto', autoComplete: 'off' }
  if (field.pick !== undefined || field.person !== undefined || field.entry !== undefined) {
    const choices: [string, string][] =
      field.pick !== undefined
        ? (field.choices ?? []).map((choice) => [choice, choice])
        : field.person !== undefined
          ? members.map(({ id, name }) => [id, name])
          : entries.map((entry) => [String(entry.id), entryName(entry)])
    return (
      <select {...text} onChange={(e) => set(e.target.value)}>
        <option value="">{field.optional ? 'None' : 'Choose…'}</option>
        {choices.map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    )
  }
  if (field.lines) return <textarea {...text} rows={4} onChange={(e) => set(e.target.value)} />
  return (
    <input
      {...text}
      type={field.day !== undefined ? 'date' : 'text'}
      inputMode={
        field.number === undefined
          ? undefined
          : field.decimals || (field.min ?? -1) < 0
            ? 'text'
            : 'numeric'
      }
      placeholder={
        name && field.number === undefined
          ? field.optional
            ? `No ${labelOf(field).toLowerCase()}`
            : labelOf(field)
          : undefined
      }
      onChange={(e) => set(e.target.value)}
    />
  )
}

/** The first text in an entry is what people know it by. */
const OWN = ['id', 'by', 'at', 'changed']
const entryName = (entry: Raw) =>
  String(
    Object.entries(entry).find(
      ([name, value]) => !OWN.includes(name) && typeof value === 'string',
    )?.[1] ?? 'Unnamed',
  )

function Rows({
  field,
  rows,
  set,
  draw,
}: {
  field: Field
  rows: Row[]
  set: (rows: Row[]) => void
  draw: (
    field: Field,
    key: string,
    row: number,
    value: string | boolean,
    set: (to: string | boolean) => void,
    label: string,
  ) => React.ReactNode
}) {
  const one = field.one ?? field.rows!
  const of = Object.entries(field.of ?? {})
  const focus = useRef(false)
  const table = useRef<HTMLOListElement>(null)
  useLayoutEffect(() => {
    if (focus.current)
      table.current?.lastElementChild
        ?.querySelector<HTMLElement>('input, select, textarea')
        ?.focus()
    focus.current = false
  }, [rows.length])
  return (
    <fieldset>
      <legend>
        {field.rows}
        {field.optional && <small> (optional)</small>}
      </legend>
      <ol ref={table}>
        {rows.map((row, at) => (
          <li key={at}>
            <span aria-hidden="true">{at + 1}</span>
            {of.map(([key, inner]) => (
              <span
                key={key}
                data-number={inner.number !== undefined || undefined}
                data-switch={inner.yes !== undefined || undefined}
              >
                {draw(
                  inner,
                  key,
                  at,
                  row[key]!,
                  (to) => set(rows.map((old, i) => (i === at ? { ...old, [key]: to } : old))),
                  `${one} ${at + 1}, ${labelOf(inner)}`,
                )}
              </span>
            ))}
            {field.count === undefined && (
              <button
                type="button"
                className="app-form-close"
                aria-label={`Remove ${one} ${at + 1}`}
                onClick={() => set(rows.filter((_, i) => i !== at))}
              >
                <X size={16} aria-hidden="true" />
              </button>
            )}
          </li>
        ))}
      </ol>
      {field.count === undefined && rows.length < MAX_ROWS && (
        <button
          type="button"
          className="app-form-more"
          onClick={() => {
            focus.current = true
            set([...rows, newRow(field)])
          }}
        >
          <Plus size={16} aria-hidden="true" /> Add {one.toLowerCase()}
        </button>
      )}
    </fieldset>
  )
}

/** The round closed first. Nothing was added, and what was typed can be kept. */
function Closed({
  title,
  name,
  one,
  at,
  text,
  changing,
  lost,
  see,
  close,
}: {
  title: string
  name: string
  one: string
  at: string
  text: string
  changing: boolean
  lost: boolean
  see?: () => void
  close: () => void
}) {
  const [copied, setCopied] = useState<boolean | null>(null)
  const first = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => first.current?.focus(), [])
  const what = lost
    ? `It closed at ${at}, before the server answered. Look there to see whether your ${one} came in.`
    : changing
      ? `It closed at ${at}, before you saved. Your ${one} is as it was.`
      : `It closed at ${at}, before you shared yours. Your ${one} wasn’t added, and nobody has seen it.`
  return (
    <>
      <header>
        <h2 id={title}>{name || 'This round'} has closed</h2>
        <CloseButton close={close} />
      </header>
      <p className="app-form-over">{what}</p>
      <footer>
        <button
          type="button"
          className="app-form-more"
          onClick={() =>
            navigator.clipboard.writeText(text).then(
              () => setCopied(true),
              () => setCopied(false),
            )
          }
        >
          {copied === null ? 'Copy what I typed' : copied ? 'Copied' : 'Couldn’t copy'}
        </button>
        <button ref={first} type="button" className="app-button" data-main onClick={see ?? close}>
          {see ? `See ${name ? name[0]!.toLowerCase() + name.slice(1) : 'the round'}` : 'Close'}
        </button>
      </footer>
      <span className="sr-only" role="status">
        {copied && 'Copied'}
      </span>
    </>
  )
}
