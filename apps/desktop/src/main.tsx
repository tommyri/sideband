import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
// First, so its rules keep yielding to the other features' styles.
import './features/display/display.css'
import App from './App'
import { installDisplay } from './features/display/preferences'
import { applyClosing } from './features/startup/closing'
import './styles.css'

const uninstallDisplay = installDisplay()
if (import.meta.hot) import.meta.hot.dispose(uninstallDisplay)
applyClosing()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
