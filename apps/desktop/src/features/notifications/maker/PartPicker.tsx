import { useId, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from 'react'
import {
  CLOSE_UP,
  LONG_FILE,
  formatTime,
  movePart,
  parseTime,
  typePart,
  type Part,
  type Waveform,
} from './model'

type Props = {
  wave: Waveform
  /** Length of the file in seconds, a guess until it is read. */
  length: number
  /** How much of the file is read, from 0 to 1. */
  read: number
  part: Part
  onChange: (part: Part) => void
  /** The part stays like this for now. */
  onDone: () => void
  /** The button to listen with. */
  children: ReactNode
}

const wholeSeconds = (time: number, within: number) => formatTime(time, within).replace(/\.\d$/, '')

type Edge = 'start' | 'end' | 'both'

/** Bars between two times. Only these are drawn, whatever the length of the file. */
function Bars({
  wave,
  from,
  to,
  count,
  part,
}: {
  wave: Waveform
  from: number
  to: number
  count: number
  part?: Part
}) {
  const step = (to - from) / count
  const paths = { on: '', off: '', unread: '' }
  for (let i = 0; i < count; i++) {
    const at = from + i * step
    const height = wave.between(at, at + step)
    const middle = at + step / 2
    const kind =
      height === undefined
        ? 'unread'
        : part && middle >= part.start && middle <= part.end
          ? 'on'
          : 'off'
    const size = Math.max(0.05, (height ?? 0) * 0.94)
    paths[kind] += `M${i + 0.15} ${(1 - size) / 2}h.7v${size}h-.7z`
  }
  return (
    <svg viewBox={`0 0 ${count} 1`} preserveAspectRatio="none" aria-hidden>
      {(['unread', 'off', 'on'] as const).map((kind) => (
        <path key={kind} className={'wave-' + kind} d={paths[kind]} />
      ))}
    </svg>
  )
}

/** A time that is applied on Enter or when it loses focus. */
function TimeField({
  label,
  value,
  within,
  onType,
}: {
  label: string
  value: number
  within: number
  onType: (to: number) => void
}) {
  const [text, setText] = useState<string>()
  const wrong = text !== undefined && parseTime(text) === undefined
  const apply = () => {
    const time = text === undefined ? undefined : parseTime(text)
    if (time !== undefined) onType(time)
    setText(undefined)
  }
  return (
    <label>
      {label}
      <input
        value={text ?? formatTime(value, within)}
        inputMode="decimal"
        aria-invalid={wrong || undefined}
        data-long={within >= 3600 || undefined}
        onChange={(event) => setText(event.target.value)}
        onBlur={apply}
        onKeyDown={(event) => {
          if (event.key === 'Enter') apply()
        }}
      />
    </label>
  )
}

export function PartPicker({ wave, length, read, part, onChange, onDone, children }: Props) {
  const long = length > LONG_FILE
  const centered = (at: Part) =>
    long
      ? Math.min(Math.max(0, (at.start + at.end - CLOSE_UP) / 2), Math.max(0, length - CLOSE_UP))
      : 0
  const [moved, setMoved] = useState<number>()
  // It stays where it is while the part does, so that nothing jumps when dragged.
  const from =
    moved !== undefined && part.start >= moved && part.end <= moved + CLOSE_UP
      ? moved
      : centered(part)
  const to = long ? Math.min(length, from + CLOSE_UP) : length
  /** What is dragged, and how far from its start it was grabbed. */
  const [drag, setDrag] = useState<{ edge: Edge; offset: number }>()
  const hint = useId()

  const timeAt = (event: PointerEvent<HTMLElement>, a: number, b: number) => {
    const box = event.currentTarget.getBoundingClientRect()
    return a + ((event.clientX - box.left) / box.width) * (b - a)
  }
  const percent = (time: number) => ((time - from) / (to - from)) * 100

  function grab(event: PointerEvent<HTMLElement>) {
    const edge = (event.target as HTMLElement).dataset.edge as Edge | undefined
    if (event.button || !edge) return
    event.currentTarget.setPointerCapture(event.pointerId)
    setMoved(from)
    setDrag({ edge, offset: timeAt(event, from, to) - part[edge === 'end' ? 'end' : 'start'] })
  }
  function pull(event: PointerEvent<HTMLElement>) {
    if (!drag) return
    const time = Math.min(Math.max(timeAt(event, from, to) - drag.offset, from), to)
    const next = movePart(part, drag.edge, time, length)
    // Within the close-up. The whole file is there to go further.
    if (next.start >= from - 0.001 && next.end <= to + 0.001) onChange(next)
  }
  function release() {
    if (drag) onDone()
    setDrag(undefined)
  }
  const keys = (edge: Edge, step: number) => ({
    onKeyDown: (event: KeyboardEvent) => {
      const way = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key]
      if (!way) return
      event.preventDefault()
      const at = edge === 'end' ? part.end : part.start
      onChange(movePart(part, edge, at + way * step * (event.shiftKey ? 10 : 1), length))
    },
    onKeyUp: (event: KeyboardEvent) => {
      if (event.key.startsWith('Arrow')) onDone()
    },
  })
  const slider = (label: string, value: number) => ({
    role: 'slider',
    tabIndex: 0,
    'aria-label': label,
    'aria-valuemin': 0,
    'aria-valuemax': Math.round(length),
    'aria-valuenow': Math.round(value * 10) / 10,
    'aria-valuetext': formatTime(value, length),
  })
  const jump = (event: PointerEvent<HTMLElement>) => {
    const at = timeAt(event, 0, length)
    const next = movePart(part, 'both', at - (part.end - part.start) / 2, length)
    setMoved(undefined)
    onChange(next)
  }

  return (
    <div className="part-picker" role="group" aria-describedby={hint} aria-label="Part to play">
      <strong>Part to play</strong>
      <small id={hint}>
        {long && read < 1
          ? 'Reading the file. You can already use the part that’s read, or type a time.'
          : long
            ? 'Choose a spot in the whole file. Then drag the box in the close-up, or type the times.'
            : 'Up to 5 seconds. Drag the box or its edges, or type the times.'}
      </small>
      {long && (
        <>
          <div
            className="wave wave-whole"
            {...slider('Spot in the whole file', part.start)}
            {...keys('both', 10)}
            onPointerDown={(event) => {
              if (event.button) return
              event.currentTarget.setPointerCapture(event.pointerId)
              jump(event)
            }}
            onPointerMove={(event) => {
              if (event.currentTarget.hasPointerCapture(event.pointerId)) jump(event)
            }}
            onPointerUp={onDone}
          >
            <Bars wave={wave} from={0} to={length} count={120} />
            <i className="wave-spot" style={{ left: `${(part.start / length) * 100}%` }} />
          </div>
          <div className="wave-ends">
            <span>{wholeSeconds(0, length)}</span>
            {read < 1 ? (
              <span>
                <progress value={read} aria-label="Reading the file" /> {Math.floor(read * 100)}%
                read
              </span>
            ) : (
              <span>Whole file</span>
            )}
            <span>{wholeSeconds(length, length)}</span>
          </div>
        </>
      )}
      <div
        className="wave"
        onPointerDown={grab}
        onPointerMove={pull}
        onPointerUp={release}
        onPointerCancel={release}
      >
        <Bars wave={wave} from={from} to={to} count={100} part={part} />
        <div
          className="wave-part"
          data-edge="both"
          style={{ left: `${percent(part.start)}%`, right: `${100 - percent(part.end)}%` }}
        >
          <span
            className="wave-edge"
            {...slider('Start of the sound', part.start)}
            {...keys('start', 0.1)}
            data-edge="start"
          />
          <span
            className="wave-edge"
            {...slider('End of the sound', part.end)}
            {...keys('end', 0.1)}
            data-edge="end"
          />
        </div>
      </div>
      {long && (
        <div className="wave-ends">
          <span>{formatTime(from, length)}</span>
          <span>Close-up, {CLOSE_UP} seconds</span>
          <span>{formatTime(to, length)}</span>
        </div>
      )}
      <div className="part-times">
        {(['start', 'end'] as const).map((edge) => (
          <TimeField
            key={edge}
            label={edge === 'start' ? 'Start' : 'End'}
            value={part[edge]}
            within={length}
            onType={(time) => {
              onChange(typePart(part, edge, time, length))
              onDone()
            }}
          />
        ))}
        <span>
          {long ? `${(part.end - part.start).toFixed(1)} s` : `of ${formatTime(length)} s`}
        </span>
        {children}
      </div>
    </div>
  )
}
