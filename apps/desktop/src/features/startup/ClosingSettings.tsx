import { Choice } from './Choice'
import { useClosing } from './closing'
import './startup.css'

export function ClosingSettings() {
  const { quits, select, error } = useClosing()
  const place = /Mac/i.test(navigator.userAgent) ? 'menu bar' : 'tray'
  return (
    <section className="startup-settings">
      <h3 id="closing-options">When you close the window</h3>
      <div role="group" aria-labelledby="closing-options">
        <Choice
          title={`Keep running in the ${place}`}
          detail={`You stay connected and in voice. Quit from the ${place} icon.`}
          selected={!quits}
          choose={() => select(false)}
        />
        <Choice
          title="Quit Sideband"
          detail="You disconnect and leave voice."
          selected={quits}
          choose={() => select(true)}
        />
      </div>
      {error && <p role="alert">{error}</p>}
    </section>
  )
}
