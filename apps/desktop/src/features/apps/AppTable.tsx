// A table in an app (#244). Without names for its columns, it is a plain list.
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { Cell, PersonPart, TablePart } from './view'

export function AppTable({
  part: { title, says, columns, rows, numbers },
  children,
  person,
  reply,
}: {
  part: TablePart
  /** Draws a cell that is more than a value. */
  children: (cell: NonNullable<Cell>, column: number) => ReactNode
  /** Draws someone who has a column. */
  person: (part: PersonPart) => ReactNode
  /** Draws a way to say something about a cell. */
  reply: (cell: Extract<Cell, { kind: 'row' | 'column' }>, column: number) => ReactNode
}) {
  const frame = useRef<HTMLDivElement>(null)
  // The keyboard only needs to stop here when there is more to the side.
  const [wide, setWide] = useState(false)
  useLayoutEffect(() => {
    const { current } = frame
    const look = () => setWide(current!.scrollWidth > current!.clientWidth + 1)
    const observer = new ResizeObserver(look)
    observer.observe(current!)
    observer.observe(current!.firstElementChild!)
    return () => observer.disconnect()
  }, [])
  return (
    <div className="app-table" data-plain={!columns.length || undefined}>
      <div ref={frame} {...(wide && { role: 'region', 'aria-label': title, tabIndex: 0 })}>
        <table>
          <caption>
            <strong dir="auto">{title}</strong>
            {says && <span dir="auto">{says}</span>}
          </caption>
          {columns.length > 0 && (
            <thead>
              <tr>
                {columns.map((name, x) => (
                  <th key={x} scope="col" data-number={numbers[x] || undefined} dir="auto">
                    {typeof name === 'string' ? name : person(name)}
                  </th>
                ))}
              </tr>
            </thead>
          )}
          <tbody>
            {rows.map((row, y) => (
              <tr key={y}>
                {row.map((cell, x) => (
                  <td
                    key={x}
                    data-number={numbers[x] || undefined}
                    data-marked={(cell?.kind === 'column' && cell.marked) || undefined}
                    dir="auto"
                  >
                    {cell ? (
                      cell.kind === 'plain' ? (
                        cell.text
                      ) : (
                        <>
                          {children(cell, x)}
                          {cell.kind === 'column' && cell.talks && reply(cell, x)}
                        </>
                      )
                    ) : columns.length ? (
                      <span className="app-nothing" aria-hidden="true">
                        –
                      </span>
                    ) : null}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  )
}
