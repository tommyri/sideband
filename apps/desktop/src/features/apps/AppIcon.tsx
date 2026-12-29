import { iconTone } from '../chat/model'

/** An app's picture, square so that it can't look like a person. */
export function AppIcon({ app: { name, icon } }: { app: { name: string; icon?: string } }) {
  return (
    <span className="app-icon" aria-hidden="true" data-tone={icon ? undefined : iconTone(name)}>
      {icon ? (
        <img src={icon} alt="" draggable={false} />
      ) : (
        Array.from(name.trim())[0]?.toLocaleUpperCase()
      )}
    </span>
  )
}
