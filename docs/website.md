# 宠物光标互动官网

[返回项目](../README.md) · [资源包格式](pet-packs.md)

## 预览和部署

直接打开 [website/index.html](../website/index.html)，或将 `website/` 的内容放在静态服务器根目录或子目录。站点使用相对路径，不依赖 Node.js、外部字体、API 密钥或数据库。视频首次点击才请求。正式托管时使用 HTTPS，正确返回 WebP、JavaScript、SVG、MP4 和 WAV 的媒体类型，为 MP4 开启字节范围请求，确认拖动播放进度时响应为 206。仅支持顺序传输的服务器可能无法跳转进度。

首页下载按钮指向 GitHub Release 的版本化 ZIP。版本号、体积和校验值与 v0.7.0 正式附件对应。更新时同步修改 `website/index.html`、`scripts/package-website.py` 和 `scripts/verify-website.py` 中的下载信息，再实测下载。不要用未经核对的本地构建替代正式版。

## 站点和离线文件

以下命令在仓库根目录运行。第一条生成可直接部署的 ZIP。第二条附加生成单文件 HTML，媒体和已核验的便携包均内嵌，适合离线演示。浏览 GitHub 和使用 ChatGPT 需要网络。

```powershell
python -X utf8 scripts/package-website.py
python -X utf8 scripts/package-website.py --release 'dist/v0.7.0/GitHub/CatCursor-v0.7.0-windows-x64.zip'
```

默认输出到 `dist/宠物光标官网/`。只部署 ZIP 解压后的静态文件。保留上一次的 ZIP。发布后若首页、视频、互动或下载异常，站点维护者可以换回上一份静态目录并刷新缓存。首次上线时可撤回该目录或切回原站点，独立的 GitHub Release 不受影响。

## 资源和交互

- 首页面向养宠人。四张 `website/art/home-*.webp` 是按预设毛色生成的居家场景示意图，不含用户照片。首屏优先载入三宝，其余三张以低优先级加载。圆形头像直接取自主图，切换时同步更换照片和应用光标。鼠标经过照片里的桌面可预览跟随，点击可进入完整体验。
- 页面尊重系统的减少动态效果选项。右下角的播放或暂停按钮控制首页与定制预览，主动触发的互动仍可使用。部署包跳过旧版风景和文字插图，以及仅用于测试的应用头像。

- `examples/website.rs` 调用桌面应用的 `art::preview` 和 `art::avatar` 绘制四套头像、首页奔跑帧和互动帧。要重绘，安装带 libwebp 的 FFmpeg 后运行 `cargo run --release --locked --example website`。每个互动动作一行 16 帧，行序与 `website/motion.js` 中的 `moves` 对应。
- `website/media/landscape.mp4` 和 `portrait.mp4` 来自《鼠标也能养宠物？》的横竖两版。保留 60 fps、24 秒和原声，长边 1440 像素。猫狗音效来自 `assets/`。
- `website/maker.js` 在本地播放对话示例。三张示例照与四组动作来自花卷的教程素材。文件名只用于展示聊天回复，页面不读取照片、生成或下载 .catpet。32 秒竖屏教程使用独立的 `website/media/tutorial.mp4`，点击播放后才加载。
- 「技能包」提供 `catcursor-pet-pack.zip`，包含 SKILL.md 和 scripts/pack.py。更新技能后运行 `python scripts/package-website.py --sync-skill`。本地打包时检查技能与源码的一致性。
- v0.7.0 起可直接用正式版导入多动作宠物包。若需复现早期预览环境，使用 `python scripts/package-website.py --preview <CatCursor-v0.7.0-preview.1-windows-x64.zip 路径>`。该模式把已标出预览版本的 Windows 客户端加入静态包和单页，下载地址指向包内文件。预览包需包含 CatCursor.exe 和同步过的技能目录。

## 验证

使用 Microsoft Edge、Python 3.10+、Pillow 10+ 和 Playwright。浏览器测试覆盖四只宠物、鼠标与触屏交互、原宣传片、聊天动画、减少动态效果、复制指令、技能内容、教程播放和七种视口。可用 `--url` 指定地址，`--preview` 传入预览 ZIP 比较实际下载文件，或使用 `--skip-download` 跳过下载客户端。动作包单独在程序的临时资源库中验证。

```powershell
python -X utf8 scripts/verify-website.py --url https://zuozishi.github.io/CatCursor/
$env:CATCURSOR_TEST_PACK = (Resolve-Path -LiteralPath '花卷.catpet').Path
cargo test --release --locked --example website import_website_pack -- --ignored --nocapture
```
