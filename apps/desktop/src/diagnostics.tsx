import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { DiagnosticsPanel } from './features/diagnostics/DiagnosticsPanel'
import { installDisplay } from './features/display/preferences'
import './styles.css'

const uninstallDisplay = installDisplay()
if (import.meta.hot) import.meta.hot.dispose(uninstallDisplay)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <DiagnosticsPanel />
  </StrictMode>,
)
