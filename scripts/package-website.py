"""Package the static site and an optional single-file offline preview."""
import argparse
import base64
import hashlib
import io
import json
import re
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "website"
DOWNLOAD = "CatCursor-v0.6.0-windows-x64.zip"
DIGEST = "ed65c964e4f5a525e0d68fccdc322a2e7859b4e0723cd6f2105a4be6318567f9"
MIME = {".mp4": "video/mp4", ".wav": "audio/wav", ".webp": "image/webp",
        ".svg": "image/svg+xml", ".zip": "application/zip"}


SKILL = ROOT / ".agents/skills/catcursor-pet-pack"
ARCHIVE = SITE / "media/catcursor-pet-pack.zip"
PREVIEW = "CatCursor-v0.7.0-preview.1-windows-x64.zip"


def skill_bytes():
    # Stable timestamps and LF endings keep the ZIP identical across platforms.
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as z:
        for item in ["SKILL.md", "scripts/pack.py"]:
            info = zipfile.ZipInfo("catcursor-pet-pack/" + item)
            info.create_system = 3
            info.external_attr = 0o100644 << 16
            z.writestr(info, (SKILL / item).read_text(encoding="utf8").encode("utf8"))
    return data.getvalue()


def site_files():
    # Only package the current theme and runtime artwork.
    for path in sorted(SITE.rglob("*")):
        if path.name in {"naifu.js", "meadow.svg", "cloud.svg", "title.svg"} or "-face." in path.name:
            continue
        if path.is_file() and path.suffix in {*MIME, ".css", ".html", ".js"}:
            yield path


def bundle(file):
    return MIME[file.suffix], base64.b64encode(file.read_bytes()).decode("ascii")


def page(preview):
    html = (SITE / "index.html").read_text(encoding="utf-8")
    if preview:
        html = re.sub(r'href="[^"]+/' + re.escape(DOWNLOAD) + '"', f'href="{PREVIEW}"', html)
        html = html.replace(f'download="{DOWNLOAD}"', f'download="{PREVIEW}"')
        html = html.replace("免费下载</a>", "下载动作预览版</a>")
        size = preview.stat().st_size / 1048576
        html = re.sub(r'<div class="version">.*?</div>',
                      f'<div class="version">Windows 11 x64 · v0.7.0-preview.1 · {size:.1f} MB</div>', html)
        html = html.replace("多组动作请使用支持 v2 的客户端，v0.6.0 仅支持单组循环。", "请用本页的动作预览版导入。")
    return html


def standalone(release, preview):
    if not preview and (release.name != DOWNLOAD or hashlib.sha256(release.read_bytes()).hexdigest() != DIGEST):
        raise ValueError("请使用与 GitHub Release 校验值一致的正式便携包")
    html = page(preview)
    if f'download="{release.name}"' not in html:
        raise ValueError("下载按钮和便携包的版本不一致")
    css = (SITE / "style.css").read_text(encoding="utf-8")
    html = re.sub(r'  <link rel="preload".*?\n', '', html)
    html = html.replace('<link rel="stylesheet" href="style.css">', f"<style>{css}</style>")
    scripts = re.findall(r'<script defer src="([^"]+)"[^>]*></script>', html)
    html = re.sub(r'  <script defer src="[^"]+"[^>]*></script>\n', '', html)
    media = {release.name: bundle(release)}
    for path in site_files():
        if path.suffix not in MIME:
            continue
        key = path.relative_to(SITE).as_posix()
        mime, encoded = bundle(path)
        if key in html and path.suffix != ".zip":
            html = html.replace(key, f"data:{mime};base64,{encoded}")
        elif path.suffix != ".svg":
            media[key] = (mime, encoded)
    code = [f"window.offlineFiles={json.dumps(media)};"]
    code.extend((SITE / name).read_text(encoding="utf-8") for name in scripts)
    return html.replace("</body>", "<script>\n" + "\n".join(code) + "\n</script>\n</body>")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sync-skill", action="store_true", help="同步官网技能附件")
    edition = parser.add_mutually_exclusive_group()
    edition.add_argument("--preview", type=Path, help="使用本地动作预览版 ZIP，页面明确标注预览版")
    edition.add_argument("--release", type=Path, help="使用已校验的正式 ZIP 额外生成离线单页")
    parser.add_argument("--output", type=Path, default=ROOT / "dist/宠物光标官网")
    args = parser.parse_args()
    data = skill_bytes()
    if args.sync_skill:
        ARCHIVE.write_bytes(data)
    if ARCHIVE.read_bytes() != data:
        parser.error("网页技能包与源码不一致，请用 --sync-skill 同步")
    if args.preview:
        if args.preview.name != PREVIEW:
            parser.error(f"预览版文件名应为 {PREVIEW}")
        with zipfile.ZipFile(args.preview) as z:
            if "CatCursor.exe" not in z.namelist() or z.testzip():
                parser.error("预览包缺少程序或校验失败")
            with zipfile.ZipFile(io.BytesIO(data)) as skill:
                for name in skill.namelist():
                    if z.read(name) != skill.read(name):
                        parser.error("预览版中的技能与网站不一致")
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / "CatCursor-官网部署包.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as site:
        for path in site_files():
            if path == SITE / "index.html":
                site.writestr("index.html", page(args.preview))
            else:
                site.write(path, path.relative_to(SITE).as_posix())
        if args.preview:
            site.write(args.preview, PREVIEW)
    print(archive, archive.stat().st_size)
    if args.release or args.preview:
        preview = args.output / "宠物光标-离线体验.html"
        preview.write_text(standalone(args.release or args.preview, args.preview), encoding="utf-8")
        print(preview, preview.stat().st_size)


if __name__ == "__main__":
    main()
