"""Exercise the static website in headless Edge. Run from the repository root."""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path
from urllib.parse import urljoin

from playwright.sync_api import sync_playwright, expect


ROOT = Path(__file__).resolve().parents[1]
ZIP = "CatCursor-v0.6.0-windows-x64.zip"
SHA256 = "ed65c964e4f5a525e0d68fccdc322a2e7859b4e0723cd6f2105a4be6318567f9"
VERIFY = ROOT / ".agents/skills/catcursor-pet-pack/scripts/pack.py"


def film(page, portrait):
    video = page.locator("video")
    page.locator("#show-film").click()
    page.wait_for_function("document.querySelector('video').currentTime > 0.15")
    dimensions = video.evaluate("v => [v.videoWidth, v.videoHeight, v.duration]")
    assert dimensions[:2] == ([810, 1440] if portrait else [1440, 810]), dimensions
    assert abs(dimensions[2] - 24) < 0.05
    video.evaluate("v => v.currentTime = 22.9")
    page.wait_for_function("document.querySelector('video').ended")
    page.locator("#film .exit").click()
    page.wait_for_function("!document.querySelector('video').hasAttribute('src')")
    assert video.evaluate("v => v.paused")
    print("宣传片播放、定位、结束、关闭通过", dimensions)


def portraits(page):
    # Check decoded content too. A missing offline asset can still leave the
    # matching selector and aria-pressed flag in the page.
    for key in ["sanbao", "erbao", "taozi", "dahuang"]:
        btn = page.locator(f".pet-picker button[data-pet={key}]")
        btn.click()
        expect(btn).to_have_attribute("aria-pressed", "true")
        photo = page.locator(".scenery .current")
        expect(photo).to_have_attribute("data-photo", key)
        assert btn.evaluate("""async btn => {
            const photo = document.querySelector('.scenery .current');
            const avatar = btn.querySelector('img');
            const sprite = new Image();
            sprite.src = asset('art/' + btn.dataset.pet + '.webp');
            await Promise.all([photo.decode(), avatar.decode(), sprite.decode()]);
            return avatar.currentSrc === photo.currentSrc &&
                getComputedStyle(document.querySelector('#hero-pet')).backgroundImage.includes(sprite.src);
        }"""), key
    page.locator(".try").click()
    expect(page.locator(".play-area")).to_have_attribute("data-pet", "dahuang")
    page.keyboard.press("Escape")
    print("四组主图、头像和光标资源解码、切换及带入体验通过")


def desk_preview(page):
    desk = page.locator(".mascot").bounding_box()
    pet = page.locator("#hero-pet")
    y = desk["y"] + desk["height"] / 2
    page.mouse.move(desk["x"] + 38, y)
    page.wait_for_function(
        "x => document.querySelector('#hero-pet').getBoundingClientRect().x < x + 15", arg=desk["x"]
    )
    page.mouse.move(desk["x"] + desk["width"] - 38, y)
    page.wait_for_function(
        "x => document.querySelector('#hero-pet').getBoundingClientRect().right > x - 15",
        arg=desk["x"] + desk["width"],
    )
    page.mouse.move(12, 12)
    page.locator("#freeze").click()
    # CSS pauses take effect on the next rendering tick. Capture the reference
    # position only once the compositor has acknowledged the pause.
    page.wait_for_function("""() => {
        const animations = document.querySelector('.runner').getAnimations({subtree: true});
        return animations.length > 0 && animations.every(a => !a.pending && a.playState === 'paused');
    }""", timeout=2000)
    before = pet.bounding_box()
    position = pet.evaluate("e => e.style.backgroundPosition")
    page.mouse.move(desk["x"] + 38, y)
    page.wait_for_timeout(240)
    assert pet.bounding_box() == before
    assert pet.evaluate("e => e.style.backgroundPosition") == position
    page.locator("#freeze").click()
    print("首屏鼠标跟随、暂停位置和动画帧通过")


def playground(page, out):
    stage = page.locator(".play-area")
    page.locator(".mascot").click()
    expect(page.locator("#playground")).to_be_visible()
    page.wait_for_timeout(350)
    for key in ["sanbao", "taozi", "erbao", "dahuang"]:
        option = page.locator(f".switcher [data-pet={key}]")
        option.click()
        expect(option).to_have_attribute("aria-pressed", "true")
        expect(stage).to_have_attribute("data-pet", key)
        page.locator(".puppet").evaluate("""e => {
            const image = new Image();
            image.src = e.style.backgroundImage.slice(5, -2);
            return image.decode();
        }""")
    page.mouse.move(500, 470)
    page.mouse.move(870, 466)
    expect(stage).to_have_attribute("data-action", "run")
    page.mouse.click(790, 388)
    expect(stage).to_have_attribute("data-action", "paw")
    page.mouse.click(790, 388, button="right")
    expect(stage).to_have_attribute("data-action", "right")
    page.mouse.down()
    page.mouse.move(710, 520, steps=6)
    expect(stage).to_have_attribute("data-action", "drag")
    page.screenshot(path=out / "drag.png")
    page.mouse.up()
    page.mouse.wheel(0, 120)
    expect(stage).to_have_attribute("data-action", "roll")
    for button in page.locator(".actions button").all():
        button.click()
        expect(stage).to_have_attribute("data-action", button.get_attribute("data-move"))
    page.locator("#sound").click()
    page.wait_for_function("voices.dog.currentTime > 0")
    page.locator("#sound").click()
    page.locator(".switcher [data-pet=erbao]").click()
    page.locator("#sound").click()
    page.wait_for_function("voices.cat.currentTime > 0")
    page.locator("#sound").click()
    page.locator(".play-area").focus()
    page.keyboard.press("ArrowLeft")
    page.keyboard.press("Space")
    expect(stage).to_have_attribute("data-action", "paw")
    page.keyboard.press("Escape")
    expect(page.locator("#playground")).not_to_be_visible()
    print("四只预设、移动、左右键、拖动、滚轮、动作按钮、猫狗音效、键盘通过")


def touch_drag_and_exit(page):
    # Simulate the actual touch sequence. A synthesized click alone cannot
    # detect a first tap swallowed after a drag on a high-density screen.
    session = page.context.new_cdp_session(page)
    try:
        def touch(event, x=0, y=0):
            points = [] if event == "touchEnd" else [{"x": x, "y": y, "id": 1}]
            session.send("Input.dispatchTouchEvent", {"type": event, "touchPoints": points})

        touch("touchStart", 110, 340)
        for step in range(1, 11):
            touch("touchMove", 110 + 15 * step, 340 + 15 * step)
        expect(page.locator(".play-area")).to_have_attribute("data-action", "drag")
        touch("touchEnd")
        page.wait_for_timeout(450)
        page.tap("#playground .exit")
        expect(page.locator("#playground")).not_to_be_visible(timeout=1500)
    finally:
        session.detach()
    print("触控拖动后轻点一次即可退出")


def verify_frames(page):
    # Sample and personal PNGs should stay visible at each frame boundary.
    page.wait_for_function("document.querySelector('.puppet canvas')?.currentFrame")
    assert page.evaluate("""async () => {
        const canvas = document.querySelector('.puppet canvas');
        const frames = artwork.length ? artwork : sampleFrames;
        // Reproduce a frame scheduled just before a pointer event.
        perform('paw');
        cancelAnimationFrame(frameId);
        render(start - 2);
        if (canvas.currentFrame !== frames[0].image) return false;
        for (let i = 0; i < frames.length; i++) {
            showArtwork(puppet, i);
            const pixels = canvas.getContext('2d').getImageData(0,0,canvas.width,canvas.height);
            if (canvas.currentFrame !== frames[i].image ||
                !pixels.data.some((v,j) => j % 4 === 3 && v > 0)) return false;
            await new Promise(requestAnimationFrame);
        }
        return true;
    }""")


def pack(page, out):
    page.locator(".add").click()
    page.wait_for_function("location.hash === '#create'")
    page.locator("#copy-prompt").click()
    expect(page.locator("#copy-status")).to_have_text("已复制")
    page.locator("[data-prompt=describe]").click()
    expect(page.locator("#prompt")).to_contain_text("奶芙")
    page.locator("#copy-prompt").click()
    expect(page.locator("#copy-status")).to_have_text("已复制")
    page.locator("[data-prompt=photo]").click()
    expect(page.locator("#prompt")).to_contain_text("照片")
    page.wait_for_timeout(500)
    page.screenshot(path=out / "create.png")
    with page.expect_download() as event:
        page.locator(".sample-file").click()
    assert event.value.suggested_filename == "奶芙.catpet"
    event.value.save_as(out / "奶芙.catpet")
    assert hashlib.sha256(event.value.path().read_bytes()).hexdigest() == (
        "7b9383c0d4189d186c175a8b3605ff523092839966f9f3911b4dcccd21b52e07"
    )
    page.locator("#trial").click()
    expect(page.locator(".puppet")).to_have_class("puppet custom")
    verify_frames(page)
    page.keyboard.press("Escape")
    submit = page.locator("#maker [type=submit]")
    submit.click()
    expect(page.locator("#guidance")).to_have_class("error")
    picker = page.locator("#file")
    picker.set_input_files({"name": "broken.png", "mimeType": "image/png", "buffer": b"oops"})
    expect(page.locator("#guidance")).to_contain_text("无法打开")
    art = ROOT / "website/art"
    picker.set_input_files([art / "erbao-face.webp"] * 33)
    expect(page.locator("#guidance")).to_contain_text("最多选择")
    for n, name in [(1, "团子"), (2, "棉花糖")]:
        inputs = [
            {"name": label, "mimeType": "image/webp", "buffer": (art / f"{key}-face.webp").read_bytes()}
            for label, key in [("10.webp", "sanbao"), ("02.webp", "erbao")][:n]
        ]
        picker.set_input_files(inputs)
        expect(page.locator("#file-info")).to_contain_text("单图" if n == 1 else "2 帧")
        for bad in ["  ", "大黄", "x" * 17]:
            page.fill("#name", bad)
            submit.click()
            expect(page.locator("#guidance")).to_have_class("error")
        page.fill("#name", name)
        page.locator("#trial").click()
        expect(page.locator(".puppet")).to_have_class("puppet custom")
        verify_frames(page)
        page.mouse.move(760, 512)
        page.wait_for_timeout(500)
        page.screenshot(path=out / f"custom-{n}.png")
        page.keyboard.press("Escape")
        with page.expect_download() as event:
            submit.click()
        dest = out / f"{name}.catpet"
        event.value.save_as(dest)
        assert event.value.suggested_filename == dest.name
        info = json.loads(dest.read_text(encoding="utf-8"))
        assert len(info["frames"]) == n and info["name"] == name
        if n == 1:
            single = info["frames"][0]
        else:
            assert info["frames"][1] == single  # 02 sorts before 10.
        subprocess.run([sys.executable, "-X", "utf8", VERIFY, "--verify", dest], check=True)
    print("提示词、示例下载、错误输入、单图及序列帧预览和导出通过")


def check_local_processing(requests, page_url):
    # Navigating to #create can make Edge request the favicon again on HTTPS.
    # Accept only the exact, bodyless icon read, never a query or upload.
    icon = urljoin(page_url, "art/logo.svg")
    for request in requests:
        if request.url.startswith(("http:", "https:")):
            assert (request.method == "GET" and request.url == icon
                    and request.post_data_buffer is None), "制作宠物时产生了非预期网络请求"


def check(browser, args):
    errors = []
    requests = []

    def open_page(width, height, **kwargs):
        page = browser.new_page(viewport={"width": width, "height": height}, **kwargs)
        page.set_default_timeout(10000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
        page.on("request", lambda r: requests.append(r))
        page.goto(args.url)
        page.wait_for_timeout(800)
        assert not any(r.url.endswith(".mp4") for r in requests), "首屏不应下载宣传片"
        requests.clear()
        return page

    out = args.output
    page = open_page(1440, 900)
    page.screenshot(path=out / "desktop.png")
    desk_preview(page)
    portraits(page)
    playground(page, out)
    film(page, False)
    requests.clear()
    pack(page, out)
    check_local_processing(requests, page.url)
    for summary in page.locator("summary").all():
        summary.click()
        assert summary.evaluate("s => s.parentElement.open")
        summary.click()
    if not args.skip_download:
        with page.expect_download(timeout=60000) as download:
            page.locator(".download").click(timeout=60000)
        assert download.value.suggested_filename == ZIP
        data = download.value.path().read_bytes()
        checksum = hashlib.sha256(data).hexdigest()
        assert checksum == SHA256, checksum
        print(f"下载 {ZIP} · {len(data)} 字节 · SHA-256 {checksum}")
    page.close()
    requests.clear()

    mobile = open_page(390, 844, has_touch=True, is_mobile=True, device_scale_factor=2,
                       reduced_motion="reduce")
    expect(mobile.locator("#freeze")).to_have_attribute("aria-label", "播放展示动画")
    mobile.screenshot(path=out / "mobile.png")
    mobile.tap(".pet-picker [data-pet=taozi]")
    expect(mobile.locator(".scenery .current")).to_have_attribute("data-photo", "taozi")
    mobile.tap(".menu")
    mobile.tap("nav [data-playground]")
    expect(mobile.locator(".play-area")).to_have_attribute("data-pet", "taozi")
    mobile.touchscreen.tap(190, 460)
    expect(mobile.locator(".play-area")).to_have_attribute("data-action", "paw")
    mobile.tap("[data-move=roll]")
    expect(mobile.locator(".play-area")).to_have_attribute("data-action", "roll")
    touch_drag_and_exit(mobile)
    film(mobile, True)
    mobile.tap(".copy p a")
    expect(mobile.locator("#choose")).to_be_in_viewport()
    mobile.tap("#trial")
    verify_frames(mobile)
    mobile.tap("#playground .exit")
    for w, h in [(320, 640), (390, 844), (768, 1024), (900, 600), (1024, 768), (1366, 768), (1920, 1080)]:
        mobile.set_viewport_size({"width": w, "height": h})
        assert mobile.evaluate("document.documentElement.scrollWidth <= innerWidth"), w
    mobile.close()
    print("触控、减少动态效果、7 种视口宽度检查通过")
    assert not errors, errors
    print("网页脚本及浏览器控制台无错误")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default=(ROOT / "website/index.html").as_uri())
    parser.add_argument("--output", type=Path, default=ROOT / "target/review/website")
    parser.add_argument("--skip-download", action="store_true")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="msedge", headless=True, args=["--mute-audio"])
        try:
            check(browser, args)
        finally:
            browser.close()
