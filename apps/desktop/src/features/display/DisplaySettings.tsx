import { Check } from 'lucide-react'
import { clocks, sizes, spacings, themes, useDisplay } from './preferences'
import { useTime } from './time'
import './display.css'

function Preview({ value }: { value: string }) {
  if (value === 'compact' || value === 'comfortable') {
    const y = value === 'compact' ? 23 : 30
    return (
      <svg aria-hidden="true" width="42" height={y + 6}>
        <circle cx="6" cy="6" r="6" fill="#afcec4" />
        <circle cx="6" cy={y} r="6" fill="#eac0ad" />
        <rect x="17" y="4" width="23" height="4" rx="2" fill="currentColor" />
        <rect x="17" y={y - 2} width="17" height="4" rx="2" fill="currentColor" />
      </svg>
    )
  }
  return (
    <span aria-hidden="true" className="theme-sample" data-preview={value}>
      <i />
      <i />
    </span>
  )
}

interface ChoicesProps<T> {
  label: string
  hint?: string
  options: readonly T[]
  current: T
  choose: (option: T) => void
  preview?: boolean
}

function Choices<T extends string | number>({
  label,
  hint,
  options,
  current,
  choose,
  preview,
}: ChoicesProps<T>) {
  return (
    <fieldset className="display-group">
      <legend>
        {label}
        {hint && <span aria-hidden="true">{hint}</span>}
      </legend>
      <div>
        {options.map((option) => (
          <label key={option} className="display-choice">
            <input
              type="radio"
              name={label}
              checked={current === option}
              value={option}
              onChange={() => choose(option)}
            />
            {preview && <Preview value={String(option)} />}
            {typeof option === 'number'
              ? option + '%'
              : option === 'system'
                ? 'Match system'
                : option.charAt(0).toUpperCase() + option.slice(1)}
            {preview && current === option && (
              <Check className="display-check" size={16} aria-hidden="true" />
            )}
          </label>
        ))}
      </div>
    </fieldset>
  )
}

export function DisplaySettings() {
  const { theme, size, clock, spacing, autoMedia } = useDisplay()
  const time = useTime()
  return (
    <div className="display-settings">
      <Choices
        label="Theme"
        options={themes}
        current={theme}
        choose={(theme) => useDisplay.setState({ theme })}
        preview
      />
      <Choices
        label="Text size"
        hint="Text and controls"
        options={sizes}
        current={size}
        choose={(size) => useDisplay.setState({ size })}
      />
      <Choices
        label="Time format"
        hint={time.clock.format(new Date(2000, 0, 1, 18, 7))}
        options={clocks}
        current={clock}
        choose={(clock) => useDisplay.setState({ clock })}
      />
      <Choices
        label="Message spacing"
        options={spacings}
        current={spacing}
        choose={(spacing) => useDisplay.setState({ spacing })}
        preview
      />
      <div className="display-group">
        <label className="display-media">
          Automatically load media
          <input
            className="settings-switch"
            type="checkbox"
            role="switch"
            aria-describedby="media-limits"
            checked={autoMedia}
            onChange={(e) => useDisplay.setState({ autoMedia: e.target.checked })}
          />
        </label>
        <p id="media-limits">
          Images up to 5 MiB and videos up to 10 MiB in chat and DMs.
          <br />
          Videos stay paused. Larger files load on request.
        </p>
      </div>
    </div>
  )
}
