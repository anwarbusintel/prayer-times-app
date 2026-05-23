import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'

const current = WebviewWindow.getCurrent()
if (current.label === 'popup') {
  document.body.classList.add('is-popup')
} else {
  document.body.classList.remove('is-popup')
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
