import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { popupLabel } from './features/stream/api'
import { ViewerPopup } from './features/stream/ViewerPopup'
import { installDisplay } from './features/display/preferences'
import './styles.css'

const uninstallDisplay = installDisplay()
if (import.meta.hot) import.meta.hot.dispose(uninstallDisplay)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ViewerPopup label={popupLabel()} />
  </StrictMode>,
)
