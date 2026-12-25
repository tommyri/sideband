// Home is drawn anew after Your stats. Its button takes the focus back.
let returning = false

export function returnFromStats() {
  returning = true
}
/** Whether the member just left Your stats. True once. */
export function returnedFromStats() {
  const was = returning
  returning = false
  return was
}
