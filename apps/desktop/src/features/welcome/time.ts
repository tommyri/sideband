// Intl knows the offset at an instant. For a wall time, try the offsets on
// both sides of a transition and require exactly one matching instant.
export function wallTime(ms: number, zone: string) {
  const format = new Intl.DateTimeFormat('en-CA', {
    timeZone: zone,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  })
  const parts = Object.fromEntries(format.formatToParts(ms).map((p) => [p.type, p.value]))
  return {
    date: [parts.year, parts.month, parts.day].join('-'),
    time: parts.hour + ':' + parts.minute,
  }
}
export function eventInstant(date: string, time: string, zone: string): number | null {
  const raw = Date.parse(date + 'T' + time + ':00Z')
  if (!Number.isFinite(raw) || !zone || !/^\d{4}-\d{2}-\d{2}$/.test(date)) return null
  const matches = new Set<number>()
  try {
    for (const day of [-1, 0, 1]) {
      const sample = raw + day * 86400000
      const local = wallTime(sample, zone)
      const instant = raw + sample - Date.parse(local.date + 'T' + local.time + ':00Z')
      const check = wallTime(instant, zone)
      if (check.date === date && check.time === time && instant >= 0) matches.add(instant)
    }
  } catch {
    return null
  }
  return matches.size === 1 ? [...matches][0]! : null
}
