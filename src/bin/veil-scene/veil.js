// Se ejecuta antes que la página. Le da `veil` y le saca lo que podría contar algo afuera.
(() => {
  const port = window.chrome && window.chrome.webview
  if (!port || window.veil) return
  const last = {}, subs = {}
  let fps = FPS, quiet = QUIET
  const language = LANGUAGE
  const tell = (kind, data) => {
    for (const fn of subs[kind] || []) {
      try { fn(data) } catch (e) { console.error(e) }
    }
  }
  port.addEventListener('message', e => {
    const m = e.data
    if (!m || typeof m !== 'object') return
    if (m.kind === 'pulso') return port.postMessage('pulso')
    if (m.kind === 'cuadros') return void (fps = m.n)
    const key = m.kind === 'opcion' ? 'opcion ' + m.id : m.kind
    // La portada solo viaja cuando cambia.
    if (m.kind === 'musica' && m.portada === undefined && last.musica) m.portada = last.musica.portada
    if (m.kind !== 'pausa' && m.kind !== 'ritmo') last[key] = m
    tell(m.kind, m)
  })
  const veil = {
    // Quien se suscribe tarde recibe enseguida lo último que hubo.
    on(kind, fn) {
      (subs[kind] = subs[kind] || []).push(fn)
      for (const k in last) if (last[k].kind === kind) fn(last[k])
      return veil
    },
    get quieto() { return quiet },
    get idioma() { return language },
    get cuadros() { return fps }
  }
  Object.defineProperty(window, 'veil', { value: Object.freeze(veil) })
  // El tope de cuadros lo pone VEIL, no la escena.
  const raf = window.requestAnimationFrame.bind(window)
  const cancel = window.cancelAnimationFrame.bind(window)
  const pending = new Map()
  let next = 1, due = 0
  window.requestAnimationFrame = fn => {
    const id = next++
    if (!pending.size) raf(run)
    pending.set(id, fn)
    return id
  }
  window.cancelAnimationFrame = id => { pending.delete(id) }
  const run = now => {
    if (now < due - 2) return void raf(run)
    due = Math.max(due + 1000 / fps, now)
    const list = [...pending.values()]
    pending.clear()
    for (const fn of list) {
      try { fn(now) } catch (e) { console.error(e) }
    }
  }
  const drop = (from, names) => {
    for (const name of names)
      try { Object.defineProperty(from, name, { value: undefined, configurable: false, writable: false }) } catch {}
  }
  drop(window, ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'WebTransport', 'open', 'print', 'alert', 'confirm', 'prompt'])
  // Con un clic de la persona, una página común podría abrir otra ventana, atrapar el puntero, mirar los
  // colores de la pantalla o escribir en el portapapeles.
  drop(window, ['showOpenFilePicker', 'showSaveFilePicker', 'showDirectoryPicker', 'EyeDropper', 'PaymentRequest', 'PresentationRequest', 'documentPictureInPicture'])
  drop(Element.prototype, ['requestPointerLock', 'requestFullscreen', 'webkitRequestFullscreen', 'webkitRequestFullScreen'])
  drop(HTMLVideoElement.prototype, ['requestPictureInPicture'])
  drop(Document.prototype, ['execCommand'])
  addEventListener('dragstart', e => e.preventDefault(), true)
  // Lo que pidió y no va a llegar: se cuenta cuál, para que la persona sepa qué le falta.
  const lost = url => {
    if (typeof url === 'string' && /^(https?|wss?|file):/i.test(url)) port.postMessage('falta ' + url.slice(0, 2000))
  }
  addEventListener('securitypolicyviolation', e => lost(e.blockedURI), true)
  addEventListener('error', e => {
    const from = e.target
    if (from && from !== window) lost(from.currentSrc || from.src || from.href)
  }, true)
  addEventListener('DOMContentLoaded', () => port.postMessage('lista'))
})()
