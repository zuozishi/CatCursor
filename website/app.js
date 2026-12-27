'use strict';

// Classic scripts keep the downloaded site usable from file:// as well as HTTP.
const $ = selector => document.querySelector(selector);
const $$ = selector => Array.from(document.querySelectorAll(selector));
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const hero = $('#hero-pet');
const bunny = $('.bunny');
let chosen = 'erbao';
let artwork = [];
// Use the same PNG bytes for the animation and for the downloadable sample.
// Decoding from the embedded bytes works directly from Explorer as well.
async function previewFrame(encoded) {
  const image = new Image();
  image.src = 'data:image/png;base64,' + encoded;
  await image.decode();
  return {encoded, image};
}

function binaryBlob(data, type) {
  const raw = atob(data);
  const bytes = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
  return new Blob([bytes], {type});
}

function downloadFile(blob, name) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

// The optional standalone HTML contains the same media and the verified ZIP.
const assetUrls = new Map();
function asset(path) {
  if (!window.offlineFiles) return path;
  if (!assetUrls.has(path)) {
    const [type, data] = window.offlineFiles[path];
    assetUrls.set(path, URL.createObjectURL(binaryBlob(data, type)));
  }
  return assetUrls.get(path);
}

if (window.offlineFiles) {
  const download = $('.download');
  download.addEventListener('click', () => { download.href = asset(download.download); }, {once:true});
}

let sampleFrames = [];
document.addEventListener('DOMContentLoaded', async () => {
  const sample = $('.sample-file');
  if (typeof samplePet === 'undefined') {
    sample.textContent = '示例加载失败，请选择图片';
    return;
  }
  sampleFrames = await Promise.all(samplePet.frames.map(previewFrame));
  sample.disabled = false;
  sample.onclick = () => downloadFile(
    new Blob([JSON.stringify(samplePet)], {type:'application/octet-stream'}), samplePet.name + '.catpet'
  );
  if (!artwork.length) showArtwork(bunny, 0);
});

function iconButton(button, label, icon) {
  button.title = label;
  button.setAttribute('aria-label', label);
  button.querySelector('use').setAttribute('href', '#' + icon);
}

function setMenu(open) {
  $('nav').classList.toggle('open', open);
  $('.menu').setAttribute('aria-expanded', String(open));
  $('.menu').setAttribute('aria-label', open ? '收起导航' : '展开导航');
}

$('.menu').onclick = () => setMenu(!$('nav').classList.contains('open'));
document.addEventListener('click', event => {
  if (!event.target.closest('.menu')) setMenu(false);
});
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && $('nav').classList.contains('open')) {
    setMenu(false);
    $('.menu').focus();
  }
});

const mascot = $('.mascot');
// A short burst on selection keeps the rest of the page still.
function sparkle() {
  for (let i = 0; i < 7; i++) {
    const star = $('.star1').cloneNode(true);
    star.setAttribute('class', 'twinkle burst');
    const angle = i * 2 * Math.PI / 7;
    star.style.left = 48 + 29 * Math.cos(angle) + '%';
    star.style.top = 42 + 37 * Math.sin(angle) + '%';
    mascot.append(star);
    star.animate([
      {opacity: 1, transform: 'scale(.6)'},
      {opacity: 1, offset: .35},
      {opacity: 0, transform: 'translate(' + 9 * Math.cos(angle) + 'cqw,' +
        9 * Math.sin(angle) + 'cqw) rotate(65deg) scale(1.3)'}
    ], {duration:560, easing:'ease-out'}).onfinish = () => star.remove();
  }
}

function choosePet(key) {
  chosen = key;
  for (const btn of $$('.pet-picker button')) {
    btn.setAttribute('aria-pressed', String(btn.dataset.pet === key));
  }
  hero.style.backgroundImage = 'url("' + asset('art/' + key + '.webp') + '")';
  if (!paused) {
    sparkle();
    hero.getAnimations().forEach(anim => anim.cancel());
    hero.animate([{transform:'scale(.76) rotate(-12deg)'}, {transform:'scale(1.06)'}, {transform:'none'}],
      {duration: 410, easing: 'ease-out'});
  }
}
$$('.pet-picker button').forEach(btn => btn.onclick = () => choosePet(btn.dataset.pet));

function position(column, columns, row, rows) {
  return (column * 100 / (columns - 1)) + '% ' + (row * 100 / (rows - 1)) + '%';
}

function showArtwork(element, index) {
  // The next PNG has already decoded. Draw it synchronously so the browser
  // never paints a blank frame while replacing a CSS background URL.
  const {image} = (artwork.length ? artwork : sampleFrames)[index];
  let canvas = element.querySelector('canvas');
  if (!canvas) {
    canvas = document.createElement('canvas');
    element.append(canvas);
  }
  if (canvas.currentFrame === image) return;
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  canvas.getContext('2d').drawImage(image, 0, 0);
  canvas.currentFrame = image;
}

let paused = reduced.matches;
const freeze = $('#freeze');
const seen = new Set();
let timer;

function animatePage() {
  clearInterval(timer);
  if (document.hidden || paused || !seen.size || $('dialog[open]')) return;
  timer = setInterval(() => {
    const t = performance.now();
    if (seen.has(hero)) {
      const frame = Math.floor(t / 52) % 16;
      hero.style.backgroundPosition = position(frame % 4, 4, Math.floor(frame / 4), 4);
    }
    if (seen.has(bunny) && (artwork.length || sampleFrames.length)) {
      const frames = artwork.length ? artwork : sampleFrames;
      showArtwork(bunny, Math.floor(t / 72) % frames.length);
    }
  }, 1000 / 30);
}

function setPause(value) {
  paused = value;
  document.body.classList.toggle('paused', value);
  iconButton(freeze, value ? '播放展示动画' : '暂停展示动画', value ? 'play' : 'pause');
  animatePage();
}
const visibility = new IntersectionObserver(entries => {
  for (const entry of entries) {
    if (entry.isIntersecting) seen.add(entry.target);
    else seen.delete(entry.target);
  }
  animatePage();
});
visibility.observe(hero);
visibility.observe(bunny);
const reveal = new IntersectionObserver(entries => {
  for (const {target, isIntersecting} of entries) {
    if (!isIntersecting) continue;
    target.classList.add('visible');
    reveal.unobserve(target);
  }
}, {rootMargin: '160px'});
reveal.observe($('.curious'));
reveal.observe($('.workbench'));
freeze.onclick = () => setPause(!paused);
setPause(paused);
reduced.addEventListener('change', () => setPause(reduced.matches));
document.addEventListener('visibilitychange', animatePage);

const film = $('#film');
const video = $('video');
for (const dialog of $$('dialog')) {
  dialog.querySelector('.exit').onclick = () => dialog.close();
  dialog.addEventListener('close', animatePage);
}
film.onclick = event => {
  if (event.target === film) film.close();
};
$('#show-film').onclick = () => {
  const portrait = matchMedia('(orientation:portrait)').matches;
  const url = asset('media/' + (portrait ? 'portrait' : 'landscape') + '.mp4');
  film.classList.toggle('portrait', portrait);
  $('#film a').href = url;
  $('#film p').hidden = true;
  video.hidden = false;
  video.src = url;
  film.showModal();
  animatePage();
  // Native controls remain available when the browser declines autoplay.
  video.play().catch(() => {});
};
video.onerror = () => {
  if (!video.hasAttribute('src')) return;
  video.hidden = true;
  $('#film p').hidden = false;
};
film.addEventListener('close', () => {
  video.pause();
  video.removeAttribute('src');
  video.load();
});
