// Server administration → Apps in the whole window, without a server:
// http://localhost:1420/e2e/install.html. install-native.ts is the server.
// install.mjs tests it.
import { server } from './install-native'
import '../src/features/display/display.css'
import App from '../src/App'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { installDisplay } from '../src/features/display/preferences'
import '../src/styles.css'

Object.assign(window, { server })
installDisplay()
createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
