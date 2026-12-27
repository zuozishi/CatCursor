# 宠物光标互动官网

[返回项目](../README.md) · [资源包格式](pet-packs.md)

## 预览和部署

直接打开 [website/index.html](../website/index.html)，或将 `website/` 的内容放在静态服务器根目录或子目录。站点使用相对路径，不依赖 Node.js、外部字体、API 密钥或数据库。视频首次点击才请求。正式托管时使用 HTTPS，正确返回 WebP、JavaScript、SVG、MP4 和 WAV 的媒体类型，为 MP4 开启字节范围请求，确认拖动播放进度时响应为 206。仅支持顺序传输的服务器可能无法跳转进度。

首页下载按钮指向 GitHub Release 的版本化 ZIP。版本号、体积和校验值与 v0.6.0 正式附件对应。更新时同步修改 `website/index.html`、`scripts/package-website.py` 和 `scripts/verify-website.py` 中的下载信息，再实测下载。不要用未经核对的本地构建替代正式版。

## 站点和离线文件

以下命令在仓库根目录运行。第一条生成可直接部署的 ZIP。第二条附加生成单文件 HTML，媒体和已核验的便携包均内嵌，适合离线演示。浏览 GitHub 和使用 ChatGPT 需要网络。

```powershell
python -X utf8 scripts/package-website.py
python -X utf8 scripts/package-website.py --release 'dist/v0.6.0/GitHub/CatCursor-v0.6.0-windows-x64.zip'
```

默认输出到 `dist/宠物光标官网/`。只部署 ZIP 解压后的静态文件。保留上一次的 ZIP。发布后若首页、视频、互动或下载异常，站点维护者可以换回上一份静态目录并刷新缓存。首次上线时可撤回该目录或切回原站点，独立的 GitHub Release 不受影响。

## 资源和交互

- 首页面向养宠人。四张 `website/art/home-*.webp` 是按预设毛色生成的居家场景示意图，不含用户照片。首屏优先载入三宝，其余三张以低优先级加载。圆形头像直接取自主图，切换时同步更换照片和应用光标。鼠标经过照片里的桌面可预览跟随，点击可进入完整体验。
- 页面尊重系统的减少动态效果选项。右下角的播放或暂停按钮控制首页与定制预览，主动触发的互动仍可使用。部署包跳过旧版风景和文字插图，以及仅用于测试的应用头像。

- `examples/website.rs` 调用桌面应用的 `art::preview` 和 `art::avatar` 绘制四套头像、首页奔跑帧和互动帧。要重绘，安装带 libwebp 的 FFmpeg 后运行 `cargo run --release --locked --example website`。每个互动动作一行 16 帧，行序与 `website/motion.js` 中的 `moves` 对应。
- `website/media/landscape.mp4` 和 `portrait.mp4` 来自《鼠标也能养宠物？》的横竖两版。保留 60 fps、24 秒和原声，长边 1440 像素。猫狗音效来自 `assets/`。
- `website/media/naifu.js` 仅含项目随附的示例数据。将原始 JSON 作为 `samplePet` 常量保存，使浏览器在本地文件模式下也能读取 24 帧和下载原包。访客选择的图片始终在浏览器内解码，导出时只写入 PNG 帧及必要字段。
- `website/maker.js` 支持 1–32 张 PNG、JPEG、WebP 静态图，按文件名自然顺序处理，单帧等比缩放到最长边 256 像素以内。动图拆帧请使用 [打包技能](../.agents/skills/catcursor-pet-pack/SKILL.md)。[ChatGPT 图像帮助](https://help.openai.com/zh-hans-cn/articles/11084440-images-in-chatgpt)介绍照片和文字创作。

## 验证

需要 Microsoft Edge、Python 3.10+、Pillow 10+ 和 Playwright。默认用浏览器从本地打开页面，并真实下载一次 GitHub 正式版 ZIP 进行 SHA-256 比对。添加 `--skip-download` 可在离线时跳过联网下载。使用 `--url` 指向预览地址或单页的文件 URI，`--output` 可指定证据目录。

```powershell
python -m pip install "Pillow>=10" playwright
python -X utf8 scripts/verify-website.py
foreach ($pack in Get-ChildItem -LiteralPath 'target/review/website' -Filter '*.catpet') {
    $env:CATCURSOR_TEST_PACK = $pack.FullName
    cargo test --release --locked --example website -- --ignored --nocapture
}
```

浏览器测试覆盖四只宠物、鼠标和触控、快捷键、声音、横竖屏视频、提示词、预览、导出、坏图与重名、下载校验和不同窗口宽度。最后一条测试在独立的临时宠物列表中导入实际导出的文件，检查 25 种动作和重复导入保护。
