"""Exercise the static website in headless Edge. Run from the repository root."""
import argparse
import hashlib
import zipfile
from pathlib import Path

from playwright.sync_api import sync_playwright, expect


ROOT = Path(__file__).resolve().parents[1]
ZIP = "CatCursor-v0.7.0-windows-x64.zip"
SHA256 = "68c37e2145542071d6195fae3109bab3bd1aaf56d2c72f1e91504c3a33b8f52f"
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


def tutorial(page, out):
    page.locator(".add").click()
    page.wait_for_function("location.hash === '#create'")
    chat = page.locator(".conversation")
    assert not page.locator("input[type=file], #maker, #trial, .sample-file").count()
    expect(chat.locator(".photos img")).to_have_count(3)
    expect(page.locator("#prompt")).to_contain_text("imagegen")
    expect(page.locator("#prompt")).to_contain_text(".catpet")
    expect(chat).to_have_attribute("data-phase", "draw", timeout=7000)
    first = page.locator(".sample-moves span").first
    start = first.get_attribute("style")
    page.wait_for_timeout(260)
    assert start != first.get_attribute("style")
    expect(chat).to_have_attribute("data-phase", "download", timeout=7000)
    page.locator("#chat-toggle").click()
    page.wait_for_timeout(500)
    page.screenshot(path=out / "chat.png")
    assert page.evaluate("""async () => {
      const image = new Image();
      image.src = asset('art/huajuan-actions.webp');
      await Promise.all([image.decode(), ...[...document.querySelectorAll('.photos img')].map(e=>e.decode())]);
      return image.naturalWidth === 600 && image.naturalHeight === 1200;
    }""")
    assert not chat.locator(".chat-file").evaluate("e => e.closest('a,button')")
    # Isolate the copy test from the desktop clipboard.
    page.evaluate("Object.defineProperty(navigator,'clipboard',{value:{async writeText(v){window.copied=v}}})")
    page.locator("#copy-prompt").click()
    assert page.evaluate("window.copied") == page.inner_text("#prompt")
    assert page.locator(".tools a").get_attribute("href") == "https://chatgpt.com/"
    with page.expect_download() as evt:
        page.locator("#skill").click()
    assert evt.value.suggested_filename == "catcursor-pet-pack.zip"
    with zipfile.ZipFile(evt.value.path()) as z:
        for name, source in [("SKILL.md", VERIFY.parent.parent / "SKILL.md"), ("scripts/pack.py", VERIFY)]:
            assert z.read("catcursor-pet-pack/"+name).decode() == source.read_text(encoding="utf8")
    page.locator("#tutorial").click()
    page.wait_for_function("document.querySelector('video').currentTime > .15")
    assert page.evaluate("video.duration === 32 && video.videoWidth === 720 && video.videoHeight === 1280")
    page.evaluate("video.currentTime=30.9")
    page.wait_for_function("video.ended")
    page.locator("#film .exit").click()
    page.locator("#chat-toggle").click()
    expect(chat).to_have_attribute("data-phase", "attach")
    print("对话动画、复制、技能 ZIP、动作图集和 32 秒教程通过")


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
    tutorial(page, out)
    assert all(r.method == "GET" and r.post_data_buffer is None for r in requests)
    for summary in page.locator("summary").all():
        summary.click()
        assert summary.evaluate("s => s.parentElement.open")
        summary.click()
    if not args.skip_download:
        if not args.preview:
            version = ZIP.removeprefix("CatCursor-").removesuffix("-windows-x64.zip")
            releases = "https://github.com/zuozishi/CatCursor/releases"
            expect(page.locator(".download")).to_have_attribute("href", f"{releases}/download/{version}/{ZIP}")
            expect(page.locator(".version a")).to_have_attribute("href", f"{releases}/tag/{version}")
            expect(page.locator(".version a")).to_have_text(version)
        with page.expect_download(timeout=60000) as download:
            page.locator(".download").click(timeout=60000)
        assert download.value.suggested_filename == (args.preview.name if args.preview else ZIP)
        data = download.value.path().read_bytes()
        checksum = hashlib.sha256(data).hexdigest()
        assert checksum == (hashlib.sha256(args.preview.read_bytes()).hexdigest() if args.preview else SHA256), checksum
        expect(page.locator(".version")).to_contain_text(f"{len(data) / 1048576:.1f} MB")
        print(f"下载 {download.value.suggested_filename} · {len(data)} 字节 · SHA-256 {checksum}")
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
    expect(mobile.locator("#skill")).to_be_in_viewport()
    expect(mobile.locator(".conversation")).to_have_attribute("data-phase", "download")
    mobile.locator(".conversation").scroll_into_view_if_needed()
    mobile.screenshot(path=out / "chat-mobile.png")
    mobile.tap("#chat-toggle")
    expect(mobile.locator(".conversation")).to_have_attribute("data-phase", "attach")
    mobile.tap("#chat-toggle")
    expect(mobile.locator(".conversation")).to_have_attribute("data-phase", "download")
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
    parser.add_argument("--preview", type=Path, help="核对本地预览包文件名及哈希")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="msedge", headless=True, args=["--mute-audio"])
        try:
            check(browser, args)
        finally:
            browser.close()
