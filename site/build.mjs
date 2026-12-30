// Собирает инструкцию и сравнение с DS4Windows на трёх языках: node site/build.mjs [папка]
import fs from 'fs'
import path from 'path'
import { fileURLToPath } from 'url'
import { C } from './compare.mjs'
const here = path.dirname(fileURLToPath(import.meta.url)), out = path.resolve(process.argv[2] || path.join(here, 'dist'))
const base = 'https://lemonchellaa.github.io/stickmorph/', repo = 'https://github.com/Lemonchellaa/stickmorph'
const exe = repo + '/releases/latest/download/Stickmorph.exe', img = path.join(here, '../docs/images')
const L = {
  ru: { dir: '', name: 'Русский', readme: '', video: 'https://www.youtube.com/shorts/YpgcNqH2oTA', pic: 'main.png',
    title: 'Игра не видит геймпад PlayStation на ПК: что делать',
    desc: 'Почему игра на ПК не видит DualShock 4, DualSense или совместимый геймпад и как это исправить: проверка в Windows, Steam Input и программа, которая показывает его как Xbox 360.',
    h1: 'Игра не видит геймпад PlayStation?',
    lead: 'Чаще всего геймпад исправен, просто игра понимает только Xbox. Проверьте четыре вещи по порядку: возможно, никакая программа вам не понадобится.',
    steps: [
      ['Видит ли геймпад сама Windows', 'Нажмите <kbd>Win</kbd> + <kbd>R</kbd>, введите <code>joy.cpl</code> и нажмите <kbd>Enter</kbd>. Геймпад должен быть в списке. Если его нет, попробуйте другой кабель: многие умеют только заряжать. По Bluetooth удерживайте <b>Share + PS</b> на DualShock 4 или <b>Create + PS</b> на DualSense, пока геймпад не начнёт мигать, и добавьте его в настройках Windows.'],
      ['Игра из Steam', 'Откройте настройки Steam, раздел «Контроллер», и включите Steam Input для контроллеров PlayStation. Steam сам покажет игре геймпад Xbox. Игру не из Steam можно добавить в библиотеку и запускать оттуда.'],
      ['Поддержка только по кабелю', 'Некоторые игры знают DualSense и DualShock 4, но лишь по USB. Если играете по Bluetooth, подключите кабель и перезапустите игру.'],
      ['Игра знает только Xbox', 'Тогда нужна программа, которая создаёт виртуальный геймпад Xbox 360 и передаёт на него ваши кнопки. Это умеют DS4Windows и Stickmorph.']],
    appH: 'Stickmorph превращает его в Xbox 360',
    app: 'Бесплатная программа для Windows 10 и 11 с открытым кодом. Один файл на 3,7 МБ. Передаёт кнопки, стики и вибрацию, меняет подсветку, а тачпад работает как мышь.',
    dl: 'Скачать для Windows', free: 'Бесплатно, один файл на 3,7 МБ, Windows 10 и 11.', send: 'Отправить на компьютер', sent: 'Ссылка скопирована', phone: 'Программа работает на компьютере. Отправьте себе ссылку в мессенджер или на почту и откройте её там.', gh: 'Открыть на GitHub', watch: 'Посмотреть видео, 1 минута', alt: 'Окно Stickmorph: геймпад, заряд, вибрация, подсветка',
    insH: 'Как установить', ins: ['Положите <code>Stickmorph.exe</code> в постоянную папку и запустите. Файл не подписан, поэтому Windows может показать предупреждение.', 'Согласитесь установить драйвер USBip: он создаёт виртуальный геймпад.', 'Перезагрузите компьютер и подключите геймпад.', 'Когда в окне появится «Xbox 360», запускайте игру.'],
    honH: 'Что проверено, а что нет', hon: 'На настоящем железе программа проверена с GamePro GPS13B, он совместим с DualShock 4. Сами DualShock 4 и DualSense пока поддерживаются экспериментально: их проверяли только на виртуальном геймпаде. Адаптивные курки не работают. Если нужны гироскоп, макросы или профили, выбирайте DS4Windows.',
    tell: 'Рассказать, как работает ваш геймпад', form: 'gamepad-ru.yml',
    qH: 'Частые вопросы', qs: [
      ['Игра видит два геймпада сразу', 'Установите из программы HidHide и включите «Скрывать настоящий геймпад от игр». И не запускайте Stickmorph вместе с DS4Windows.'],
      ['На экране кнопки A, B, X, Y вместо крестика и круга', 'Так и должно быть: игра думает, что подключён Xbox. Крестик работает как A, круг как B, квадрат как X, треугольник как Y.'],
      ['Нужна ли программа, если у геймпада есть режим Xbox', 'Нет. Переключите геймпад в режим XInput, и игры увидят его сами.']],
    foot: 'Stickmorph сделан вместе с ИИ и распространяется по лицензии MIT. PlayStation, DualShock, DualSense и Xbox — товарные знаки их владельцев, программа с ними не связана.' },
  uk: { dir: 'uk/', name: 'Українська', readme: '/blob/main/README.uk.md', pic: 'uk/main.png',
    title: 'Гра не бачить геймпад PlayStation на ПК: що робити',
    desc: 'Чому гра на ПК не бачить DualShock 4, DualSense або сумісний геймпад і як це виправити: перевірка у Windows, Steam Input і програма, яка показує його як Xbox 360.',
    h1: 'Гра не бачить геймпад PlayStation?',
    lead: 'Найчастіше геймпад справний, просто гра розуміє лише Xbox. Перевірте чотири речі по черзі: можливо, жодна програма вам не знадобиться.',
    steps: [
      ['Чи бачить геймпад сама Windows', 'Натисніть <kbd>Win</kbd> + <kbd>R</kbd>, введіть <code>joy.cpl</code> і натисніть <kbd>Enter</kbd>. Геймпад має бути у списку. Якщо його немає, спробуйте інший кабель: багато кабелів уміють лише заряджати. Для Bluetooth утримуйте <b>Share + PS</b> на DualShock 4 або <b>Create + PS</b> на DualSense, доки геймпад не почне блимати, і додайте його в налаштуваннях Windows.'],
      ['Гра зі Steam', 'Відкрийте налаштування Steam, розділ «Контролер», і ввімкніть Steam Input для контролерів PlayStation. Steam сам покаже грі геймпад Xbox. Гру не зі Steam можна додати до бібліотеки й запускати звідти.'],
      ['Підтримка лише через кабель', 'Деякі ігри знають DualSense і DualShock 4, але тільки через USB. Якщо граєте через Bluetooth, під’єднайте кабель і перезапустіть гру.'],
      ['Гра знає лише Xbox', 'Тоді потрібна програма, яка створює віртуальний геймпад Xbox 360 і передає на нього ваші кнопки. Це вміють DS4Windows і Stickmorph.']],
    appH: 'Stickmorph перетворює його на Xbox 360',
    app: 'Безкоштовна програма для Windows 10 і 11 з відкритим кодом. Один файл на 3,7 МБ. Передає кнопки, стіки й вібрацію, змінює підсвічування, а тачпад працює як миша.',
    dl: 'Завантажити для Windows', free: 'Безкоштовно, один файл на 3,7 МБ, Windows 10 і 11.', send: 'Надіслати на комп’ютер', sent: 'Посилання скопійовано', phone: 'Програма працює на комп’ютері. Надішліть собі посилання в месенджер або на пошту й відкрийте його там.', gh: 'Відкрити на GitHub', alt: 'Вікно Stickmorph: геймпад, заряд, вібрація, підсвічування',
    insH: 'Як встановити', ins: ['Покладіть <code>Stickmorph.exe</code> у постійну теку й запустіть. Файл не підписано, тому Windows може показати попередження.', 'Погодьтеся встановити драйвер USBip: він створює віртуальний геймпад.', 'Перезавантажте комп’ютер і під’єднайте геймпад.', 'Коли у вікні з’явиться «Xbox 360», запускайте гру.'],
    honH: 'Що перевірено, а що ні', hon: 'На справжньому залізі програму перевірено з GamePro GPS13B, він сумісний із DualShock 4. Самі DualShock 4 і DualSense поки підтримуються експериментально: їх перевіряли лише на віртуальному геймпаді. Адаптивні курки не працюють. Якщо потрібні гіроскоп, макроси або профілі, обирайте DS4Windows.',
    tell: 'Розповісти, як працює ваш геймпад', form: 'gamepad-uk.yml',
    qH: 'Часті запитання', qs: [
      ['Гра бачить одразу два геймпади', 'Встановіть із програми HidHide і ввімкніть «Приховувати справжній геймпад від ігор». І не запускайте Stickmorph разом із DS4Windows.'],
      ['На екрані кнопки A, B, X, Y замість хрестика й кола', 'Так і має бути: гра вважає, що під’єднано Xbox. Хрестик працює як A, коло як B, квадрат як X, трикутник як Y.'],
      ['Чи потрібна програма, якщо геймпад має режим Xbox', 'Ні. Перемкніть геймпад у режим XInput, і ігри побачать його самі.']],
    foot: 'Stickmorph створено разом зі ШІ, ліцензія MIT. PlayStation, DualShock, DualSense і Xbox — торговельні марки їхніх власників, програма з ними не пов’язана.' },
  en: { dir: 'en/', name: 'English', readme: '/blob/main/README.en.md', pic: 'en/main.png',
    title: 'PC game does not detect your PlayStation controller: how to fix it',
    desc: 'Why a PC game does not detect a DualShock 4, DualSense or compatible controller, and how to fix it: check Windows, Steam Input, or show it to games as an Xbox 360 pad.',
    h1: 'Game not detecting your PlayStation controller?',
    lead: 'The controller is usually fine. The game just understands Xbox pads only. Check these four things in order: you may not need any extra software.',
    steps: [
      ['Does Windows see the controller', 'Press <kbd>Win</kbd> + <kbd>R</kbd>, type <code>joy.cpl</code> and press <kbd>Enter</kbd>. The controller should be on the list. If it is not, try another cable: many can only charge. For Bluetooth, hold <b>Share + PS</b> on a DualShock 4 or <b>Create + PS</b> on a DualSense until it flashes, then add it in Windows settings.'],
      ['The game is on Steam', 'Open Steam settings, go to Controller and enable Steam Input for PlayStation controllers. Steam will present an Xbox pad to the game. You can also add a non-Steam game to your library and start it from there.'],
      ['Cable-only support', 'Some games support DualSense and DualShock 4, but only over USB. If you play over Bluetooth, plug in a cable and restart the game.'],
      ['The game only knows Xbox', 'You need an app that creates a virtual Xbox 360 controller and passes your buttons to it. DS4Windows and Stickmorph both do this.']],
    appH: 'Stickmorph turns it into an Xbox 360 pad',
    app: 'A free, open-source app for Windows 10 and 11. One 3.7 MB file. It passes on buttons, sticks and rumble, controls the lightbar, and lets the touchpad work as a mouse.',
    dl: 'Download for Windows', free: 'Free, one 3.7 MB file, Windows 10 and 11.', send: 'Send to my computer', sent: 'Link copied', phone: 'The app runs on a computer. Send yourself the link in a messenger or by email and open it there.', gh: 'View on GitHub', alt: 'Stickmorph window: controller, battery, rumble, lightbar',
    insH: 'How to install', ins: ['Put <code>Stickmorph.exe</code> in a permanent folder and run it. The file is not signed, so Windows may show a warning.', 'Agree to install the USBip driver: it creates the virtual controller.', 'Restart the computer and connect the controller.', 'When the window shows “Xbox 360”, start your game.'],
    honH: 'What is tested and what is not', hon: 'On real hardware, the app has been tested with a GamePro GPS13B, which is DualShock 4 compatible. DualShock 4 and DualSense support is experimental: they were checked with a virtual device only. Adaptive triggers do not work. If you need gyro, macros or profiles, choose DS4Windows.',
    tell: 'Tell us how your controller works', form: 'gamepad-en.yml',
    qH: 'Common questions', qs: [
      ['The game sees two controllers', 'Install HidHide from the app and turn on the option that hides the real controller from games. Do not run Stickmorph together with DS4Windows.'],
      ['The game shows A, B, X, Y instead of cross and circle', 'That is expected: the game thinks an Xbox pad is connected. Cross works as A, circle as B, square as X, triangle as Y.'],
      ['Do I need this if my controller has an Xbox mode', 'No. Switch the controller to XInput mode and games will see it on their own.']],
    foot: 'Stickmorph is made with the help of AI and released under the MIT licence. PlayStation, DualShock, DualSense and Xbox are trademarks of their owners, and the app is not affiliated with them.' } }

const blob = (R, a, n, rot = 0) => { let p = []; for (let i = 0; i < 360; i += 2) { const t = i * Math.PI / 180, r = R + a * Math.cos(n * (t - rot)); p.push((r * Math.cos(t)).toFixed(1) + ' ' + (r * Math.sin(t)).toFixed(1)) } return 'M' + p.join('L') + 'Z' }
const btn = (d, c) => `<svg viewBox="-50 -50 100 100" aria-hidden="true"><path class="s" d="${blob(44, 4, 8)}"/><g fill="none" stroke="${c}" stroke-width="7" stroke-linejoin="round" stroke-linecap="round">${d}</g></svg>`
const marks = [btn('<path d="M0-19L19 14H-19Z"/>', '#7DEBBB'), btn('<circle r="18"/>', '#FFA79A'), btn('<path d="M-15-15L15 15M15-15L-15 15"/>', '#A9CBFF'), btn('<path d="M-16-16H16V16H-16Z"/>', '#FFB1DF')]
const css = `@font-face{font-family:F;src:url(R/RobotoFlex-Regular.ttf);font-weight:400;font-display:swap}@font-face{font-family:F;src:url(R/RobotoFlex-Bold.ttf);font-weight:700;font-display:swap}@font-face{font-family:W;src:url(R/RobotoFlex-Wide.ttf);font-display:swap}
:root{--bg:#8CE0C8;--hi:#38CDB0;--ink:#00261C;--soft:#C9F2E5;color-scheme:light}*{box-sizing:border-box}html{-webkit-text-size-adjust:100%}
body{margin:0;background:var(--bg);color:var(--ink);font:400 1.125rem/1.6 F,system-ui,sans-serif;overflow-x:hidden}
.w{max-width:60rem;margin:0 auto;padding:0 1.5rem;position:relative}
h1,h2,h3{font-family:W,F,sans-serif;font-weight:400;letter-spacing:-.02em;text-wrap:balance;margin:0}
h1{font-size:clamp(2.1rem,6.4vw,4.25rem);line-height:1.06;max-width:14ch}h2{font-size:clamp(1.6rem,3.6vw,2.4rem);line-height:1.15}h3{font-size:1.2rem;line-height:1.3;letter-spacing:-.01em}
p{margin:0;max-width:62ch}a{color:inherit;text-underline-offset:.18em}a:focus-visible,summary:focus-visible{outline:3px solid var(--ink);outline-offset:3px;border-radius:.5rem}
nav{display:flex;flex-wrap:wrap;gap:.25rem 1.25rem;padding:1.5rem 0;justify-content:space-between;align-items:baseline}nav b{font-family:W;font-weight:400;font-size:1.15rem}nav span{display:flex;gap:1.1rem;font-size:1rem}nav [aria-current]{text-decoration:none;font-weight:700}
.bg{position:absolute;z-index:-1;fill:var(--hi);width:58rem;right:-19rem;top:-17rem}header{padding-bottom:4rem;position:relative;isolation:isolate;overflow-x:clip}
header p{font-size:1.3rem;line-height:1.5;margin-top:1.4rem;max-width:44ch}.marks{display:flex;gap:.6rem;margin-top:2rem}.marks svg{width:3.9rem}.s{fill:var(--ink)}
.steps{list-style:none;margin:0;padding:0 0 5rem;display:grid;gap:2.4rem;counter-reset:n}.steps li{counter-increment:n;display:grid;grid-template-columns:4rem 1fr;gap:0 1rem}.steps li:before{content:counter(n);font:400 3rem/1 W,F;grid-row:span 2}.steps p{margin-top:.4rem}
code,kbd{font:inherit;font-weight:700;background:var(--soft);border-radius:.4rem;padding:.05em .4em}
.app{background:var(--ink);color:var(--soft);padding:4.5rem 0}.app p{margin:1rem 0 1.8rem}.app a:focus-visible{outline-color:var(--bg)}.app img{display:block;width:100%;height:auto;margin-top:3rem}
.go{display:flex;flex-wrap:wrap;gap:1rem 1.6rem;align-items:center}.dl{background:var(--bg);color:var(--ink);font-weight:700;font-size:1.2rem;text-decoration:none;padding:.9rem 1.7rem;border-radius:2rem;transition:border-radius .2s}.dl:hover{border-radius:.8rem}
.get{margin-top:1.8rem}header .dl{background:var(--ink);color:var(--soft)}header .get p{font-size:1.05rem;margin-top:.8rem}button.dl{font-family:inherit;line-height:inherit;border:0;cursor:pointer}button.dl:focus-visible{outline:3px solid currentColor;outline-offset:3px}.ph,.phone .pc{display:none}.phone .ph{display:inline-block}.phone p.ph{display:block}
.app h2.in{margin-top:4rem}.app ol{margin:1.2rem 0 0;padding-left:1.4rem;max-width:62ch;display:grid;gap:.6rem}.app code{background:#0F4A3A}
.end{padding-top:4.5rem;padding-bottom:3rem;display:grid;gap:4rem}.end p{margin:1rem 0}.q{display:grid;gap:1.6rem;margin-top:1.6rem}.q p{margin:.3rem 0 0}footer{font-size:.95rem;padding-bottom:3rem}
@media(max-width:36rem){.steps li{grid-template-columns:2.4rem 1fr;gap:0 .6rem}.steps li:before{font-size:2rem}.marks svg{width:3.2rem}.bg{width:40rem;right:-17rem;top:-9rem}}@media(prefers-reduced-motion:reduce){*{transition:none!important}}`
const sub = 'ds4windows/'
const table = '.cmp{border-collapse:collapse;width:100%;margin-top:1.6rem}.cmp th,.cmp td{text-align:left;vertical-align:top;padding:.8rem 1rem .8rem 0;border-bottom:2px solid var(--hi)}.cmp thead th{font-weight:700}.cmp tbody th{font-weight:400}.cmp td{font-weight:700;width:24%}.pick{display:grid;grid-template-columns:1fr 1fr;gap:2.5rem;padding:4rem 0}.pick p{margin-top:.8rem}@media(max-width:36rem){.pick{grid-template-columns:1fr}.cmp{font-size:1rem}.cmp th,.cmp td{padding-right:.6rem}}'
const get = t => `<a class="dl pc" href="${exe}">${t.dl}</a><button class="dl ph" type="button">${t.send}</button>`
// Одна страница: p — путь внутри языка, body — содержимое <main>
function page(k, t, p, { title, desc, h1, lead, ld, body, style = '', marks: m = '' }) {
  const R = (t.dir + p).split('/').slice(0, -1).map(() => '..').join('/') || '.', url = base + t.dir + p
  const html = `<!DOCTYPE html>
<html lang="${k}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${title}</title>
<meta name="description" content="${desc}"><link rel="canonical" href="${url}">
${Object.entries(L).map(([c, x]) => `<link rel="alternate" hreflang="${c}" href="${base + x.dir + p}">`).join('')}<link rel="alternate" hreflang="x-default" href="${base}en/${p}">
<meta property="og:type" content="article"><meta property="og:title" content="${title}"><meta property="og:description" content="${desc}"><meta property="og:url" content="${url}"><meta property="og:image" content="${base}social.png"><meta name="twitter:card" content="summary_large_image"><meta name="theme-color" content="#8CE0C8"><link rel="icon" href="${R}/icon.png">
<style>${css.replaceAll('url(R/', `url(${R}/`)}${style}</style><script>if(/Android|iPhone|iPad|iPod/i.test(navigator.userAgent))document.documentElement.className='phone'</script><script type="application/ld+json">${JSON.stringify(ld)}</script></head><body>
<header><div class="w"><svg class="bg" viewBox="-400 -400 800 800" aria-hidden="true"><path d="${blob(365, 24, 9, .2)}"/></svg>
<nav><b>${p ? `<a href="${R}/${t.dir}">Stickmorph</a>` : 'Stickmorph'}</b><span>${Object.entries(L).map(([c, x]) => `<a href="${R}/${x.dir}${p}" lang="${c}" hreflang="${c}"${c == k ? ' aria-current="page"' : ''}>${x.name}</a>`).join('')}</span></nav>
<h1>${h1}</h1><p>${lead}</p><div class="get">${get(t)}<p class="pc">${t.free}</p><p class="ph">${t.phone}</p></div>${m}</div></header>
<main>${body(R)}</main>
<footer class="w"><p>${t.foot}</p></footer><script>for(const b of document.querySelectorAll('button.dl'))b.onclick=async()=>{const u=${JSON.stringify(url)};try{if(navigator.share)await navigator.share({title:'Stickmorph',url:u});else{await navigator.clipboard.writeText(u);b.textContent=${JSON.stringify(t.sent)}}}catch(e){if(e.name!=='AbortError')prompt('',u)}}</script></body></html>`
  fs.mkdirSync(path.join(out, t.dir, p), { recursive: true }); fs.writeFileSync(path.join(out, t.dir, p, 'index.html'), html)
  console.log(k, p || '/', title.length, desc.length)
}
fs.rmSync(out, { recursive: true, force: true })
for (const [k, t] of Object.entries(L)) {
  const ld = { '@context': 'https://schema.org', '@graph': [
    { '@type': 'FAQPage', inLanguage: k, mainEntity: t.qs.map(([q, a]) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: a } })) },
    { '@type': 'SoftwareApplication', name: 'Stickmorph', operatingSystem: 'Windows 10, Windows 11', applicationCategory: 'UtilitiesApplication', license: repo + '/blob/main/LICENSE', url: repo, downloadUrl: exe, offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' } }] }

  page(k, t, '', { title: t.title, desc: t.desc, h1: t.h1, lead: t.lead, ld, marks: `<div class="marks">${marks.join('')}</div>`, body: R => `<div class="w"><ol class="steps">${t.steps.map(([h, p]) => `<li><h2 style="font-size:1.45rem">${h}</h2><p>${p}</p></li>`).join('')}</ol></div>
<section class="app"><div class="w"><h2>${t.appH}</h2><p>${t.app}</p><div class="go"><a class="dl pc" href="${exe}">${t.dl}</a><button class="dl ph" type="button">${t.send}</button><a href="${repo + t.readme}">${t.gh}</a>${t.video ? `<a href="${t.video}">${t.watch}</a>` : ''}</div>
<img src="${R}/window-${k}.png" width="1670" height="1044" alt="${t.alt}" loading="lazy"><h2 class="in">${t.insH}</h2><ol>${t.ins.map(x => `<li>${x}</li>`).join('')}</ol></div></section>
<div class="w end"><section><h2>${t.honH}</h2><p>${t.hon}</p><p><a href="${R}/${t.dir}${sub}">${C[k].link}</a></p><p><a href="${repo}/issues/new?template=${t.form}">${t.tell}</a></p></section>
<section><h2>${t.qH}</h2><div class="q">${t.qs.map(([q, a]) => `<div><h3>${q}</h3><p>${a}</p></div>`).join('')}</div></section></div>` })
  const c = C[k]
  page(k, t, sub, { title: c.title, desc: c.desc, h1: c.h1, lead: c.lead, style: table, ld: { ...ld, '@graph': ld['@graph'].slice(1) }, body: R => `<div class="w"><section><h2>${c.tH}</h2><table class="cmp"><thead><tr>${c.cols.map(v => v ? `<th scope="col">${v}</th>` : '<td></td>').join('')}</tr></thead><tbody>${c.rows.map(([n, a, b]) => `<tr><th scope="row">${n}</th><td>${a}</td><td>${b}</td></tr>`).join('')}</tbody></table></section>
<div class="pick"><section><h2>${c.bH}</h2><p>${c.b}</p></section><section><h2>${c.aH}</h2><p>${c.a}</p></section></div></div>
<section class="app"><div class="w"><h2>${c.mH}</h2><ol>${c.m.map(v => `<li>${v}</li>`).join('')}</ol><div class="go" style="margin-top:2rem">${get(t)}<a href="${repo + t.readme}">${t.gh}</a></div>
<img src="${R}/window-${k}.png" width="1670" height="1044" alt="${t.alt}" loading="lazy"></div></section>
<div class="w end"><section><h2>${c.hH}</h2><p>${c.h}</p><p><a href="${repo}/blob/main/tools/ram.ps1">${c.script}</a></p></section><section><h2>${t.honH}</h2><p>${t.hon}</p><p><a href="${R}/${t.dir}">${c.back}</a></p></section></div>` })
  fs.copyFileSync(path.join(img, t.pic), path.join(out, `window-${k}.png`))
}
for (const f of ['RobotoFlex-Regular.ttf', 'RobotoFlex-Bold.ttf', 'RobotoFlex-Wide.ttf', 'icon.png']) fs.copyFileSync(path.join(here, f), path.join(out, f))
fs.copyFileSync(path.join(img, 'social.png'), path.join(out, 'social.png'))
fs.writeFileSync(path.join(out, '.nojekyll'), '')
// Подтверждение сайта в Google Search Console: без этого файла доступ пропадёт
fs.writeFileSync(path.join(out, 'google9bf1b901591743f0.html'), 'google-site-verification: google9bf1b901591743f0.html')
fs.writeFileSync(path.join(out, 'robots.txt'), `User-agent: *\nAllow: /\nSitemap: ${base}sitemap.xml\n`)
fs.writeFileSync(path.join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${Object.values(L).flatMap(t => ['', sub].map(p => `<url><loc>${base + t.dir + p}</loc></url>`)).join('')}</urlset>\n`)
