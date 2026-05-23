import { } from 'react'
import './App.css'
import Settings from './Settings'
import Popup from './Popup'
import { WebviewWindow } from '@tauri-apps/api/webviewWindow'

function App() {
  const isPopup = WebviewWindow.getCurrent().label === 'popup'

  if (isPopup) {
    return <Popup />
  }
  return <Settings />
}

export default App
