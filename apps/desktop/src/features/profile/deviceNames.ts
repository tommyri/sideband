/** "A", "A and B", "A, B and C", then "A, B, C and 2 more". */
export function listNames(names: string[]) {
  if (names.length <= 1) return names.join('')
  if (names.length > 3) return `${names.slice(0, 3).join(', ')} and ${names.length - 3} more`
  return `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`
}
