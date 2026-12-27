"""Package the static site and an optional single-file offline preview."""
import argparse
import base64
import hashlib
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


def site_files():
    # Only package the current theme and runtime artwork.
    for path in sorted(SITE.rglob("*")):
        if path.name in {"meadow.svg", "cloud.svg", "title.svg"} or "-face." in path.name:
            continue
        if path.is_file() and path.suffix in {*MIME, ".css", ".html", ".js"}:
            yield path


def bundle(file):
    return MIME[file.suffix], base64.b64encode(file.read_bytes()).decode("ascii")


def standalone(release):
    if release.name != DOWNLOAD or hashlib.sha256(release.read_bytes()).hexdigest() != DIGEST:
        raise ValueError("请使用与 GitHub Release 校验值一致的正式便携包")
    html = (SITE / "index.html").read_text(encoding="utf-8")
    if f'download="{release.name}"' not in html:
        raise ValueError("下载按钮和便携包的版本不一致")
    css = (SITE / "style.css").read_text(encoding="utf-8")
    html = re.sub(r'  <link rel="preload".*?\n', '', html)
    html = html.replace('<link rel="stylesheet" href="style.css">', f"<style>{css}</style>")
    scripts = re.findall(r'<script defer src="([^"]+)"[^>]*></script>', html)
    html = re.sub(r'  <script defer src="[^"]+"[^>]*></script>\n', '', html)
    media = {DOWNLOAD: bundle(release)}
    for path in site_files():
        if path.suffix not in MIME:
            continue
        key = path.relative_to(SITE).as_posix()
        mime, encoded = bundle(path)
        if key in html:
            html = html.replace(key, f"data:{mime};base64,{encoded}")
        elif path.suffix != ".svg":
            media[key] = (mime, encoded)
    code = [f"window.offlineFiles={json.dumps(media)};"]
    code.extend((SITE / name).read_text(encoding="utf-8") for name in scripts)
    return html.replace("</body>", "<script>\n" + "\n".join(code) + "\n</script>\n</body>")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", type=Path, help="使用已校验的正式 ZIP 额外生成离线单页")
    parser.add_argument("--output", type=Path, default=ROOT / "dist/宠物光标官网")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    archive = args.output / "CatCursor-官网部署包.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as site:
        for path in site_files():
            site.write(path, path.relative_to(SITE).as_posix())
    print(archive, archive.stat().st_size)
    if args.release:
        preview = args.output / "宠物光标-离线体验.html"
        preview.write_text(standalone(args.release), encoding="utf-8")
        print(preview, preview.stat().st_size)


if __name__ == "__main__":
    main()
