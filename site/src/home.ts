const menu = document.querySelector<HTMLButtonElement>('.menu')!
const nav = document.querySelector<HTMLElement>('#navigation')!

function toggleMenu(open: boolean) {
  nav.classList.toggle('open', open)
  menu.setAttribute('aria-expanded', String(open))
}

menu.onclick = event => {
  toggleMenu(!nav.classList.contains('open'))
  if (!event.detail && nav.classList.contains('open')) nav.querySelector('a')!.focus()
}
nav.addEventListener('focusout', event => {
  if (!nav.contains(event.relatedTarget as Node) && event.relatedTarget !== menu) toggleMenu(false)
})
document.addEventListener('click', event => {
  if (!menu.contains(event.target as Node)) toggleMenu(false)
})
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && nav.classList.contains('open')) {
    toggleMenu(false)
    menu.focus()
  }
})

const brand = document.querySelector<HTMLButtonElement>('.brand')!
const services = brand.querySelectorAll('span')
const reduce = matchMedia('(prefers-reduced-motion: reduce)')
let current = 0
let rotation: number
let visible = false
let manual = false

function sizeBrand() {
  brand.style.width = services[current].offsetWidth + 'px'
}

function displayBrand() {
  clearTimeout(rotation)
  brand.disabled = reduce.matches
  brand.classList.toggle('alternate', current === 1)
  brand.setAttribute('aria-label', reduce.matches ? 'Codex 与 Antigravity' : '切换服务，当前为 ' + services[current].textContent)
  sizeBrand()
  if (visible && !document.hidden && !manual && !reduce.matches) rotation = window.setTimeout(cycle, 3800)
}

function cycle() {
  current = 1 - current
  displayBrand()
}

brand.onclick = () => {
  manual = true
  cycle()
}
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting
  displayBrand()
}).observe(brand)
document.addEventListener('visibilitychange', displayBrand)
reduce.addEventListener('change', displayBrand)
window.addEventListener('resize', sizeBrand)

// 窄屏只展示特写，不加载桌面应用。
const wide = matchMedia('(min-width: 940px)')
function loadDemo() {
  if (!wide.matches) return
  const frame = document.querySelector<HTMLIFrameElement>('#demo iframe')!
  frame.onload = () => {
    // iframe 内的焦点不会触发父页的 :focus-within。
    frame.contentWindow!.addEventListener('focus', () => frame.classList.add('active'), { once: true })
  }
  frame.src = './demo/'
  wide.removeEventListener('change', loadDemo)
}
wide.addEventListener('change', loadDemo)
loadDemo()

const platform = navigator.platform
if (/^Mac/.test(platform)) document.querySelector('#downloads')!.classList.add('mac')
if (/^Win/.test(platform)) document.querySelector('#downloads')!.classList.add('windows')
