// When a custom emoji was added, in the system's format, as elsewhere in the
// app (DeviceList, AuditLog). Both remove confirmations, the picker's and the
// Manage emoji page's, and the page's rows use it.
const day = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short' })
const dayWithYear = new Intl.DateTimeFormat(undefined, {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
})
const spokenDay = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'long' })
const spokenDayWithYear = new Intl.DateTimeFormat(undefined, {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
})

/** “2 Dec” (or “Dec 2”), with the year when it is not this year. */
export function addedOn(at: number, spoken = false, now = new Date()) {
  const date = new Date(at)
  const thisYear = date.getFullYear() === now.getFullYear()
  return (
    spoken ? (thisYear ? spokenDay : spokenDayWithYear) : thisYear ? day : dayWithYear
  ).format(date)
}
