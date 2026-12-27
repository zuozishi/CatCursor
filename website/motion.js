'use strict';

const playground = $('#playground');
const field = $('.play-area');
const follower = $('.follower');
const puppet = $('.puppet');
const switcher = $('.switcher');
const customPet = 'custom';
const sound = $('#sound');
const voices = {cat: new Audio(), dog: new Audio()};

// Row in the native sheet (examples/website.rs), duration in milliseconds.
const moves = {
  idle: [0, 3200], walk: [1, 720], run: [2, 420], paw: [3, 360],
  right: [4, 360], drag: [5, 560], roll: [6, 700], sit: [7, 2600],
  meow: [8, 1050], purr: [9, 1500], stretch: [10, 1600], sleep: [11, 2800],
  brush: [12, 2000], lens: [13, 2400],
};
const pointer = {x: 0, y: 0, speed: 0, down: null, left: false, moving: 0};
let active, action, start, until, lastInput, backwards, frameId, size;
let audible = false;

function stopSounds() {
  Object.values(voices).forEach(voice => voice.pause());
}
function voice() {
  if (!audible || active === customPet) return;
  const dog = active === 'dahuang';
  const clip = dog ? voices.dog : voices.cat;
  if (!clip.src) clip.src = asset(dog ? 'media/bark.wav' : 'media/meow.wav');
  clip.currentTime = 0;
  clip.play().catch(() => {});
}
function setAction(next, now) {
  if (next === 'meow') voice();
  action = next;
  start = now;
  field.dataset.action = next;
  puppet.classList.toggle('sleep', next === 'sleep' && active === customPet);
  for (const button of $$('.actions button')) {
    button.classList.toggle('selected', button.dataset.move === next);
  }
}
function perform(next, reverse = false) {
  const now = performance.now();
  lastInput = now;
  backwards = reverse;
  until = now + moves[next][1];
  setAction(next, now);
}

function selectDemoPet(key) {
  stopSounds();
  active = key;
  field.dataset.pet = key;
  const custom = key === customPet;
  puppet.classList.toggle('custom', custom);
  puppet.style.backgroundImage = custom ? 'none' : 'url("' + asset('art/' + key + '-moves.webp') + '")';
  puppet.replaceChildren();
  for (const button of [...switcher.children]) {
    button.setAttribute('aria-pressed', String(button.dataset.pet === key));
  }
  sound.disabled = custom;
  sound.style.visibility = custom ? 'hidden' : '';
  $('.actions').hidden = custom;
  $('.helper strong').textContent = matchMedia('(pointer:coarse)').matches
    ? '滑动手指，和它互动' : '移动鼠标，和它互动';
  $('.helper span').textContent = custom ? '单图跟随移动 · 多帧循环播放'
    : matchMedia('(pointer:coarse)').matches ? '轻点拍爪 · 拖动玩球 · 点下方按钮试动作'
    : '点击拍爪 · 拖动玩球 · 滚轮翻滚';
  lastInput = performance.now();
  until = 0;
  pointer.speed = 0;
  pointer.moving = 0;
  setAction('idle', lastInput);
}

function centerPet() {
  pointer.x = field.clientWidth / 2;
  pointer.y = field.clientHeight * .61;
  pointer.left = false;
  pointer.down = null;
  size = puppet.offsetWidth;
}

function openDemo(key) {
  if (key === customPet && !artwork.length && !sampleFrames.length) {
    $('#choose').focus();
    return;
  }
  switcher.replaceChildren();
  for (const option of [...$$('.pet-picker button'), ...(key === customPet ? [$('#preview')] : [])]) {
    const btn = document.createElement('button');
    const id = option.dataset.pet || customPet;
    btn.dataset.pet = id;
    btn.ariaLabel = id === customPet ? '自制宠物' : option.textContent.trim();
    const avatar = document.createElement('img');
    avatar.alt = '';
    avatar.src = id === customPet ? (artwork[0] || sampleFrames[0]).image.src : option.querySelector('img').src;
    btn.append(avatar);
    btn.onclick = () => {
      centerPet();
      selectDemoPet(id);
    };
    switcher.append(btn);
  }
  field.classList.remove('started');
  playground.showModal();
  field.focus({preventScroll:true});
  animatePage();
  centerPet();
  selectDemoPet(key);
  render(performance.now());
}
$$('[data-playground]').forEach(btn => btn.onclick = () => openDemo(chosen));
$('#trial').onclick = $('#preview').onclick = () => openDemo(customPet);
playground.onclose = () => {
  cancelAnimationFrame(frameId);
  stopSounds();
  switcher.replaceChildren();
  puppet.style.backgroundImage = '';
  puppet.replaceChildren();
};
window.addEventListener('resize', () => { if (playground.open) centerPet(); });
sound.onclick = () => {
  audible = !audible;
  sound.setAttribute('aria-pressed', String(audible));
  iconButton(sound, audible ? '关闭叫声' : '开启叫声', audible ? 'audio' : 'muted');
  if (audible) {
    centerPet();
    perform('meow');
  } else stopSounds();
};
for (const button of $$('.actions button')) {
  button.onclick = () => {
    centerPet();
    perform(button.dataset.move);
  };
}

function reaction(now) {
  if (pointer.down?.drag) return 'drag';
  if (now < until) return action;
  if (now - pointer.moving < 120) return pointer.speed > .62 ? 'run' : 'walk';
  const rest = now - lastInput;
  if (rest > 12000) return 'sleep';
  if (rest > 9100 && rest < 10700) return 'stretch';
  if (rest > 5900 && rest < 7400) return 'purr';
  if (rest > 3000) return 'sit';
  return 'idle';
}

// Only the pet is mirrored. The small dot stays precisely under the pointer.
function render(now) {
  if (!playground.open) return;
  frameId = requestAnimationFrame(render);
  const next = reaction(now);
  if (action !== next) setAction(next, now);
  const [row, duration] = moves[action];
  const idle = ['idle','sit','sleep'].includes(action);
  const staticFrame = idle && (reduced.matches || paused);
  // Input can arrive after the timestamp chosen for this animation frame.
  const elapsed = Math.max(0, now - start);
  let phase = staticFrame ? .3 : (elapsed / duration) % 1;
  if (backwards && action === 'roll') phase = 1 - phase;
  const custom = active === customPet;
  const dir = pointer.left ? -1 : 1;
  let x = -size * .5, y = -size * .81;
  if (custom) {
    const frames = artwork.length ? artwork : sampleFrames;
    showArtwork(puppet, Math.floor(phase * frames.length) % frames.length);
    const lift = idle ? 2 : action === 'run' ? 16 : 8;
    y -= lift * Math.abs(Math.sin(phase * Math.PI * 2));
  } else {
    puppet.style.backgroundPosition = position(Math.floor(phase * 16) % 16, 16, row, 14);
  }
  x -= dir * size * (custom ? .36 : action === 'drag' ? .3 : action === 'right' ? -.15 : .18);
  // Keep the entire animal available even on the edges of a small touch screen.
  const margin = size * (custom ? .19 : .07);
  x = Math.max(-pointer.x - margin, Math.min(field.clientWidth - pointer.x - size + margin, x));
  y = Math.max(-pointer.y - margin, Math.min(field.clientHeight - pointer.y - size + margin, y));
  const scale = custom ? .61 : 1;
  follower.style.transform = 'translate(' + pointer.x + 'px,' + pointer.y + 'px)';
  puppet.style.transform = 'translate(' + x + 'px,' + y + 'px) scale(' + dir * scale + ',' + scale + ')';
}

function move(x, y) {
  const now = performance.now();
  const dx = x - pointer.x;
  const dist = Math.hypot(dx, y - pointer.y);
  if (!dist) return;
  pointer.speed = dist / Math.max(5, Math.min(now - pointer.moving, 80));
  if (Math.abs(dx) > 1) pointer.left = dx < 0;
  pointer.x = x;
  pointer.y = y;
  lastInput = pointer.moving = now;
  if (pointer.down && Math.hypot(x - pointer.down.x, y - pointer.down.y) > 5) {
    pointer.down.drag = true;
    until = 0;
  }
  field.classList.add('started');
}
function tap(button) {
  perform(button === 2 ? 'right' : 'paw');
  if (reduced.matches || paused) return;
  const ring = document.createElement('i');
  ring.className = 'ripple';
  ring.style.left = pointer.x + 'px';
  ring.style.top = pointer.y + 'px';
  ring.onanimationend = () => ring.remove();
  field.append(ring);
}
// A fast touch drag can be treated as a fling and swallow the next tap.
// The field already handles dragging through Pointer Events. Keep the
// browser gesture off this surface only, leaving the controls untouched.
field.addEventListener('touchmove', event => {
  if (event.cancelable) event.preventDefault();
}, {passive: false});
field.onpointermove = event => {
  if (event.isPrimary) move(event.clientX, event.clientY);
};
field.onpointerdown = event => {
  if (!event.isPrimary) return;
  event.preventDefault();
  field.focus({preventScroll:true});
  field.setPointerCapture(event.pointerId);
  move(event.clientX, event.clientY);
  pointer.down = {x:pointer.x, y:pointer.y};
  tap(event.button);
};
field.onpointerup = field.onpointercancel = field.onlostpointercapture = () => {
  pointer.down = null;
};
field.oncontextmenu = event => event.preventDefault();
field.onwheel = event => {
  event.preventDefault();
  move(event.clientX, event.clientY);
  if (action !== 'roll' || performance.now() > until - 250 || backwards !== (event.deltaY < 0)) {
    perform('roll', event.deltaY < 0);
  }
};
field.onkeydown = event => {
  const arrows = {ArrowLeft:[-32,0],ArrowRight:[32,0],ArrowUp:[0,-32],ArrowDown:[0,32]};
  if (event.key === ' ') {
    event.preventDefault();
    tap(0);
  } else if (Object.hasOwn(arrows, event.key)) {
    event.preventDefault();
    const [dx,dy] = arrows[event.key];
    move(Math.min(field.clientWidth - 5, Math.max(5, pointer.x + dx)),
      Math.min(field.clientHeight - 5, Math.max(5, pointer.y + dy)));
  }
};
