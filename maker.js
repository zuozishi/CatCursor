'use strict';

// A local animation only. This page never reads a visitor's photos or calls a model.
const chatDemo = $('.conversation');
const chatPlay = $('#chat-toggle');
const actionSamples = $$('.sample-moves span');
const actionRows = [1, 2, 4, 3];
const actionPeriods = [720, 620, 480, 2800];
const stage = $('.progress');
const promptText = $('#prompt');
const example = promptText.textContent;
const skillLink = $('#skill');
if (window.offlineFiles) skillLink.href = asset('media/catcursor-pet-pack.zip');
chatDemo.style.setProperty('--cat', 'url("' + asset('art/huajuan-actions.webp') + '")');
let copyTimer;

$('#copy-prompt').onclick = async () => {
  let message;
  try {
    await navigator.clipboard.writeText(example);
    message = '已复制';
  } catch {
    const range = document.createRange();
    range.selectNodeContents(promptText);
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    message = '已选中，请复制';
    try {
      if (document.execCommand('copy')) {
        message = '已复制';
        selection.removeAllRanges();
      }
    } catch { /* The selection remains available for manual copy. */ }
  }
  $('#copy-prompt span').textContent = $('#copy-status').textContent = message;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    $('#copy-prompt span').textContent = '复制示例指令';
    $('#copy-status').textContent = '';
  }, 2200);
};

let demoVisible = false;
let demoRunning = !paused;
let lastPreference = paused;
let chatTimer;
let elapsed = 0;
let lastTick = 0;

function drawConversation(ms) {
  const pos = ms % 12500;
  const reveal = (element, time) => element.classList.toggle('pending', pos < time);
  reveal($('.attachment'), 370);
  reveal($('.question'), 820);
  reveal(stage, 2010);
  const result = pos < 4900 ? 'imagegen 正在绘制花卷的动作帧…'
    : pos < 6200 ? '正在把 32 帧打包成 8 组动作…' : '花卷的 8 组动作打包好了。';
  if (stage.textContent !== result) stage.textContent = result;
  actionSamples.forEach((sample, i) => {
    reveal(sample, 2540 + i * 490);
    const frame = Math.floor(ms * 4 / actionPeriods[i]) % 4;
    sample.style.setProperty('--pose', position(frame, 4, actionRows[i], 8));
  });
  reveal($('.chat-file'), 6200);
  chatDemo.dataset.phase = pos < 820 ? 'attach' : pos < 2010 ? 'prompt' : pos < 6200 ? 'draw' : 'download';
}

function updateConversation() {
  clearInterval(chatTimer);
  if (lastPreference !== paused) {
    demoRunning = !paused;
    lastPreference = paused;
    elapsed = 0;
  }
  iconButton(chatPlay, demoRunning ? '暂停对话演示' : '播放对话演示', demoRunning ? 'pause' : 'play');
  if (!demoRunning) {
    // Reduced-motion visitors still see all the information.
    drawConversation(7600);
    return;
  }
  if (!demoVisible || document.hidden || $('dialog[open]')) return;
  lastTick = performance.now();
  drawConversation(elapsed);
  chatTimer = setInterval(() => {
    const now = performance.now();
    elapsed += now - lastTick;
    lastTick = now;
    drawConversation(elapsed);
  }, 55);
}
chatPlay.onclick = () => {
  demoRunning = !demoRunning;
  if (demoRunning) elapsed = 0;
  updateConversation();
};
document.addEventListener('cat-playback', updateConversation);
new IntersectionObserver(([entry]) => {
  demoVisible = entry.isIntersecting;
  updateConversation();
}, {threshold: .12}).observe(chatDemo);
drawConversation(7600);
updateConversation();
