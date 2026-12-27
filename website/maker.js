'use strict';

const pick = $('#file');
const choose = $('#choose');
const maker = $('#maker');
const exportButton = maker.querySelector('[type=submit]');
const petName = $('#name');
const guidance = $('#guidance');
const copyPrompt = $('#copy-prompt');
const presetNames = $$('.pet-picker button').map(btn => btn.textContent.trim());
const order = new Intl.Collator('zh-CN', {numeric:true});
const MiB = 1024 * 1024;
let copyTimer;

const prompts = {
  photo: $('#prompt').textContent,
  describe: '请画一只叫奶芙的小白兔，戴蓝色星星围巾，粉色耳朵，像一枚可爱的桌面光标贴纸。圆润粗描边，全身朝右，四周留白。请生成正方形透明背景的 PNG，不加文字和阴影。'
};
for (const tab of $$('[data-prompt]')) {
  tab.onclick = () => {
    for (const item of $$('[data-prompt]')) item.setAttribute('aria-pressed', String(item === tab));
    $('#prompt').textContent = prompts[tab.dataset.prompt];
    copyPrompt.querySelector('span').textContent = '复制提示词';
    $('#copy-status').textContent = '';
    clearTimeout(copyTimer);
  };
}

copyPrompt.onclick = async () => {
  const prompt = $('#prompt');
  let copied = false;
  try {
    await navigator.clipboard.writeText(prompt.textContent);
    copied = true;
  } catch {
    // A non-secure LAN preview may have no Clipboard API.
    const range = document.createRange();
    range.selectNodeContents(prompt);
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    try { copied = document.execCommand('copy'); } catch { /* Leave text selected. */ }
    if (copied) selection.removeAllRanges();
  }
  const message = copied ? '已复制' : '已选中，请复制';
  $('#copy-status').textContent = message;
  copyPrompt.querySelector('span').textContent = message;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => copyPrompt.querySelector('span').textContent = '复制提示词', 2400);
};

function report(text, error = false) {
  guidance.textContent = text;
  guidance.classList.toggle('error', error);
}

// Decode static sources locally. Re-encoding strips source metadata, and the
// 256 px bounding box guarantees the app's total pixel limit even at 32 frames.
async function encodeFrame(file) {
  if (!['image/png','image/webp','image/jpeg'].includes(file.type)) {
    throw new Error('请选择 PNG、JPG 或 WebP 静态图片。');
  }
  if (file.size > 20 * MiB) throw new Error('单张图片不能超过 20 MB。');
  const image = new Image();
  const url = URL.createObjectURL(file);
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d', {willReadFrequently:true});
  try {
    await new Promise((resolve,reject) => {
      image.onload = resolve;
      image.onerror = () => reject(new Error('图片无法打开，请检查格式或换一张。'));
      image.src = url;
    });
    if (image.naturalWidth * image.naturalHeight > 32000000) {
      throw new Error('原图超过 3200 万像素，请先缩小图片。');
    }
    const ratio = Math.min(1, 256 / Math.max(image.naturalWidth, image.naturalHeight));
    canvas.width = Math.max(1, Math.round(image.naturalWidth * ratio));
    canvas.height = Math.max(1, Math.round(image.naturalHeight * ratio));
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
  } finally {
    URL.revokeObjectURL(url);
  }
  const rgba = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  if (!rgba.some((value, i) => i % 4 === 3 && value > 0)) {
    throw new Error('有一帧完全透明，请换一张能看见宠物的图片。');
  }
  const png = canvas.toDataURL('image/png');
  return png.split(',')[1];
}

choose.onclick = () => pick.click();
pick.onchange = async () => {
  const files = [...pick.files].sort((a,b) => order.compare(a.name, b.name));
  pick.value = '';
  if (!files.length) return;
  if (files.length > 32) return report('一次最多选择 32 张图片。', true);
  choose.disabled = exportButton.disabled = $('#trial').disabled = $('#preview').disabled = true;
  try {
    const frames = [];
    let bytes = 0;
    for (const file of files) {
      report('正在处理第 ' + (frames.length + 1) + ' 张，共 ' + files.length + ' 张…');
      const frame = await encodeFrame(file);
      bytes += frame.length;
      if (bytes > 8 * MiB) throw new Error('资源包超过 8 MB，请减少图片数量。');
      frames.push(frame);
    }
    artwork.forEach(frame => URL.revokeObjectURL(frame.src));
    artwork = frames.map(previewFrame);
    $('.sample-file').hidden = true;
    $('#file-info').hidden = false;
    $('#file-info').textContent = frames.length === 1 ? '单图预览' : frames.length + ' 帧 · 按文件名顺序播放';
    $('#preview').ariaLabel = '在线体验我的宠物';
    bunny.classList.add('personal');
    bunny.style.backgroundPosition = 'center';
    showArtwork(bunny, 0);
    report('取一个 1–16 字的名字，导出后在「我的宠物」右侧点 ＋ 导入。');
    if (!petName.value) petName.focus({preventScroll:true});
  } catch (error) {
    report(error.message + (artwork.length ? ' 仍保留上次预览。' : ''), true);
  } finally {
    choose.disabled = exportButton.disabled = $('#trial').disabled = $('#preview').disabled = false;
  }
};

maker.onsubmit = event => {
  event.preventDefault();
  if (!artwork.length) {
    report('请先选择为宠物制作的图片，再取名导出。', true);
    choose.focus();
    return;
  }
  const name = petName.value.trim();
  if (!name || [...name].length > 16 || /[\p{Cc}\u202a-\u202e\u2066-\u2069]/u.test(name)) {
    report('名字应为 1–16 个字符，不能含控制符。', true);
    petName.focus();
    return;
  }
  if (presetNames.includes(name)) {
    report('这个名字已被预设占用，请换一个。', true);
    petName.focus();
    return;
  }
  const random = crypto.getRandomValues(new Uint32Array(3));
  const id = 'pet-' + [...random].map(n => n.toString(16).padStart(8,'0')).join('');
  const data = JSON.stringify({format:1, id, name, frames:artwork.map(frame => frame.encoded)});
  const pack = new Blob([data], {type:'application/octet-stream'});
  if (pack.size > 8 * MiB) return report('资源包超过 8 MB，请减少图片数量。', true);
  const filename = name.replace(/[<>:"/\\|?*]/g, '_') + '.catpet';
  downloadFile(pack, filename);
  report('已生成 ' + filename + '。打开宠物光标，点「我的宠物」右侧的 ＋ 导入。');
};
