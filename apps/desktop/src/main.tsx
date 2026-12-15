import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { isDiagnosticsWindow } from './features/diagnostics/api'
import { DiagnosticsPanel } from './features/diagnostics/DiagnosticsPanel'
import App from './App'
import { popupLabel } from './features/stream/api'
import { ViewerPopup } from './features/stream/ViewerStage'
import { installDisplay } from './features/display/preferences'
import './styles.css'

const popup = popupLabel()
const diagnostics = isDiagnosticsWindow()
const uninstallDisplay = installDisplay()
if (import.meta.hot) import.meta.hot.dispose(uninstallDisplay)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {diagnostics ? <DiagnosticsPanel /> : popup ? <ViewerPopup label={popup} /> : <App />}
  </StrictMode>,
)
