import type { Ref } from 'react'
import { deviceMissing, type AudioEnvironment, type DeviceKind } from './store'

export function DeviceSelect({
  env,
  kind,
  value,
  selectRef,
  disabled,
  onChange,
}: {
  env: AudioEnvironment
  kind: DeviceKind
  value: string | null
  selectRef?: Ref<HTMLSelectElement>
  disabled: boolean
  onChange: (value: string | null) => void
}) {
  const input = kind === 'input'
  const devices = env.devices.filter((device) => device[kind])
  const defaultId = input ? env.defaultInput : env.defaultOutput
  const name = devices.find((device) => device.id === defaultId)?.name
  const missing = deviceMissing(env, kind, value)
  return (
    <select
      ref={selectRef}
      aria-label={input ? 'Microphone' : 'Output device'}
      aria-invalid={missing || undefined}
      disabled={disabled}
      value={value ?? ''}
      onChange={(event) => onChange(event.target.value || null)}
    >
      <option value="">
        {!devices.length
          ? input
            ? 'No microphone'
            : 'No output device'
          : name
            ? 'System default · ' + name
            : 'System default'}
      </option>
      {value && missing && <option value={value}>Unavailable device — choose another</option>}
      {devices.map((device) => (
        <option key={device.id} value={device.id}>
          {device.name}
        </option>
      ))}
    </select>
  )
}
