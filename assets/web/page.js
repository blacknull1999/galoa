// Trình duyệt bắt buộc phải có đoạn này để nạp WebAssembly. Nó chỉ chuyển chuột, phím, mạng cho Rust và đưa ảnh Rust vẽ lên màn hình;
// không có luật nào của app ở đây.
const canvas = document.querySelector('canvas'), pen = canvas.getContext('2d', { alpha: false }), box = document.querySelector('textarea')
const enc = new TextEncoder(), dec = new TextDecoder()
let app, k = 1, asked = false, timer = 0, ws, wait = [], lost = 0

const text = (p, n) => dec.decode(new Uint8Array(app.memory.buffer, p, n))
const copy = (p, n) => new Uint8Array(app.memory.buffer, p, n).slice()
const give = (f, data, ...rest) => {
  const b = typeof data === 'string' ? enc.encode(data) : new Uint8Array(data)
  if (!b.length) return f(0, 0, ...rest)
  const p = app.alloc(b.length)
  new Uint8Array(app.memory.buffer, p, b.length).set(b)
  return f(p, b.length, ...rest)
}
const css = c => '#' + (c & 0xffffff).toString(16).padStart(6, '0')

const page = {
  now: () => performance.now(),
  send: (p, n) => { const s = text(p, n); ws?.readyState === 1 ? ws.send(s) : s.includes('"do":"open"') || wait.push(s) },
  edit_set: (p, n) => { box.value = text(p, n); return lines() },
  edit_at: (x, y, w, h) => {
    Object.assign(box.style, { display: 'block', left: x * k + 'px', top: y * k + 'px', width: w + 'px', height: h + 'px', fontSize: '15px', lineHeight: '20px', transform: `scale(${k})` })
  },
  edit_hide: () => { box.style.display = 'none' },
  edit_focus: () => box.focus(),
  edit_look: (bg, fg, p, n) => { box.style.color = box.style.caretColor = css(fg); box.placeholder = text(p, n); document.documentElement.style.colorScheme = (bg & 255) < 128 ? 'dark' : 'light' },
  clip: (p, n) => { navigator.clipboard?.writeText(text(p, n)).catch(() => {}) },
  save: (p, n, q, m) => {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([copy(q, m)]))
    a.download = text(p, n)
    a.click()
    setTimeout(() => URL.revokeObjectURL(a.href), 60000)
  },
  pick: (p, n) => {
    const i = document.createElement('input')
    Object.assign(i, { type: 'file', multiple: true, accept: text(p, n), onchange: () => upload(i.files) })
    i.click()
  },
  keep: (p, n) => { try { localStorage.setItem('galoa', text(p, n)) } catch {} },
  oops: (p, n) => { console.error(text(p, n)) },
}

// Số dòng đang có trong ô nhập, để Rust chừa đủ chỗ.
function lines() { const h = box.style.height; box.style.height = '0'; const n = Math.max(1, Math.round(box.scrollHeight / 20)); box.style.height = h; return n }
function typed() { give(app.typed, box.value, lines()); draw() }

function draw() { if (!asked) { asked = true; clearTimeout(timer); requestAnimationFrame(show) } }
function show() {
  asked = false
  const next = app.frame(), w = app.wide(), h = app.tall()
  const m = Math.round(app.margin() * scale())
  const cw = Math.round(innerWidth * devicePixelRatio), ch = Math.round(innerHeight * devicePixelRatio)
  if (canvas.width !== cw || canvas.height !== ch) { canvas.width = cw; canvas.height = ch; canvas.style.width = innerWidth + 'px'; canvas.style.height = innerHeight + 'px' }
  if (w && h) pen.putImageData(new ImageData(new Uint8ClampedArray(app.memory.buffer, app.pixels(), w * h * 4), w, h), -m, -m)
  if (next >= 0) timer = setTimeout(draw, next)
}
const scale = () => devicePixelRatio * k
// Màn hình nhỏ hơn cỡ tối thiểu của app thì thu nhỏ cả trang.
function resize() { k = Math.min(1, innerWidth / 760, innerHeight / 480); app.size(innerWidth / k, innerHeight / k, scale()); draw() }

function connect() {
  ws = new WebSocket(new URL('ws', location.href.replace(/^http/, 'ws')))
  ws.binaryType = 'arraybuffer'
  ws.onopen = () => { lost = 0; give(app.failed, ''); wait.splice(0).forEach(s => ws.send(s)); draw() }
  ws.onmessage = e => { typeof e.data === 'string' ? give(app.message, e.data) : give(app.blob, e.data); draw() }
  // Trượt một lần thì nối lại ngay; trượt nữa mới báo mất mạng.
  ws.onclose = () => { if (lost++) { give(app.failed, 'NET'); draw() } setTimeout(connect, lost > 1 ? 2000 : 200) }
}
async function upload(files) {
  for (const f of files) {
    try {
      const r = await fetch('file?name=' + encodeURIComponent(f.name), { method: 'POST', body: f })
      const s = await r.text()
      give(r.ok ? app.picked : app.failed, s || 'NET')
    } catch { give(app.failed, 'NET') }
    draw()
  }
}

function insert(s) { box.setRangeText(s, box.selectionStart, box.selectionEnd, 'end'); typed() }
box.addEventListener('input', typed)
box.addEventListener('paste', async e => {
  const d = e.clipboardData
  if (d.files.length && !d.getData('text/plain')) { e.preventDefault(); return upload(d.files) }
  const html = d.getData('text/html')
  if (!html) return
  // Nội dung có định dạng thì máy chủ đổi thành markdown; không được thì dán chữ thường.
  e.preventDefault()
  const plain = d.getData('text/plain')
  try { const r = await fetch('markdown', { method: 'POST', body: html }); insert(r.ok ? await r.text() : plain) } catch { insert(plain) }
})
addEventListener('dragover', e => e.preventDefault())
addEventListener('drop', e => { e.preventDefault(); upload(e.dataTransfer.files) })

const move = (kind, e) => { const r = app.mouse(kind, e.clientX / k, e.clientY / k); canvas.style.cursor = ['default', 'pointer', 'text'][r & 3]; if (r & 4) draw() }
// Ngón tay kéo thì cuộn; chạm nhanh thì là bấm.
let finger = null
canvas.addEventListener('pointerdown', e => {
  if (e.button) return
  canvas.setPointerCapture(e.pointerId)
  if (e.pointerType === 'touch') { finger = { x: e.clientX, y: e.clientY, moved: false }; move(0, e); return }
  e.preventDefault()
  move(1, e)
})
canvas.addEventListener('pointermove', e => {
  if (!finger) return move(0, e)
  const d = e.clientY - finger.y
  if (!finger.moved && Math.hypot(d, e.clientX - finger.x) < 8) return
  finger.moved = true
  finger.y = e.clientY
  app.wheel(d / k)
  draw()
})
canvas.addEventListener('pointerup', e => {
  if (finger) { if (!finger.moved) move(1, e); finger = null }
  move(2, e)
  if (e.pointerType === 'touch') move(3, e)
})
canvas.addEventListener('pointercancel', e => { finger = null; move(2, e); move(3, e) })
canvas.addEventListener('pointerleave', e => { if (!finger) move(3, e) })
addEventListener('wheel', e => {
  if (e.target === box && box.scrollHeight > box.clientHeight + 2) return
  e.preventDefault()
  app.wheel(-e.deltaY * [1, 20, 400][e.deltaMode] * 0.8)
  draw()
}, { passive: false })
addEventListener('keydown', e => {
  if (e.isComposing) return
  const inside = e.target === box, ctrl = e.ctrlKey || e.metaKey
  let n = 0
  if (e.key === 'Enter' && inside) n = e.shiftKey ? 0 : 1
  else if (e.key === 'Escape') n = 2
  else if (e.key === 'Tab') n = e.shiftKey ? 4 : 3
  else if (!inside && (e.key === 'Enter' || e.key === ' ')) n = 5
  else if (!inside && ctrl && e.key === 'a') n = 6
  else if (!inside && ctrl && e.key === 'c') n = 7
  if (!n) return
  const r = app.key(n)
  if (n < 6 || r) e.preventDefault()
  if (n === 3 || n === 4) (r === 2 ? box : canvas).focus()
  draw()
})
addEventListener('resize', resize)

// Một lần tải có thể treo hoặc trượt giữa đường, nên quá 12 giây thì bỏ và tải lại.
const get = async (f, n = 5) => {
  try {
    const r = await fetch(f, { signal: AbortSignal.timeout(n > 2 ? 12000 : 60000) })
    if (!r.ok) throw Error(f)
    return await r.arrayBuffer()
  } catch (e) { if (n < 2) throw e; await new Promise(r => setTimeout(r, 300)); return get(f, n - 1) }
}
const [code, ...fonts] = await Promise.all([get('page.wasm'), ...[0, 1, 2, 3, 4].map(i => get(i + '.ttf'))])
app = (await WebAssembly.instantiate(code, { page })).instance.exports
fonts.forEach(f => give(app.font, f))
let old = ''
try { old = localStorage.getItem('galoa') ?? '' } catch {}
// Trang không có phông chữ Trung nên máy tiếng Trung mở bằng tiếng Anh.
give((p, n) => app.start(Math.max(0, ['en', '-', 'ru', 'vi'].indexOf(navigator.language.slice(0, 2))), matchMedia('(prefers-color-scheme: dark)').matches ? 1 : 0, p, n), old)
await document.fonts.load('15px galoa').catch(() => {})
resize()
box.focus()
connect()
