"""The README's pictures, drawn by the programs themselves.

Every WinRust window can draw one frame of itself into a PNG with no window on screen (`--render`, see ui/src/render.rs and
plugins/topbar/src/render.rs), from demo data, never from this machine's files: the Start launcher has a made-up machine of its
own (`start_demo.rs`), the panels a made-up desktop, the apps their demo backends. This script asks each exe for the frames the
README shows, dark and light, and lays each one out the same way: cut out with rounded transparent corners, a soft shadow, on an
"obsidian" backdrop of 16:10, so that every picture of the feature table has the same size and framing and reads on GitHub's light
and dark themes alike. The pictures are written as WebP.

    python scripts\\readme-shots.py                    # after scripts\\build-all.ps1 and
                                                       # cargo build --release -p plugin-launcher --example installer-ui
    python scripts\\readme-shots.py --out <dir>        # somewhere else than docs\\screenshots

Needs Pillow with WebP (pip install pillow); run it with the normal python (not `-I`, which hides a per-user Pillow).
Never pass `real` to the Start launcher or render `search`: those show this machine's own apps, files and account.
"""
import argparse
import os
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SCALE = 1.5
RADIUS = 24  # the app window's corner, 16 DIPs, at the renders' scale 1.5
PANEL_RADIUS = 35  # quick settings: 22 DIPs and their 1-DIP ring, at 1.5
FEATURE = (1600, 1000)  # every picture of the feature table: the backdrop's size before it is saved at FEATURE_W
FEATURE_W = 1200
STAGE = (5, 7, 12)  # the panels' made-up desktop behind what they draw (plugins/topbar/src/render.rs)

# the screen under the bar's settings: small enough to read them in the picture
SET = ["width=1200", "height=750"]

# (render name, exe, arguments after the PNG path, flag); every one is drawn dark and with `light`
RENDERS = [
    # the Start launcher of its made-up machine, the whole screen with the bar
    ("start-default", "topbar.exe", ["start", "state=default"], "--render-panel"),
    ("start-picker", "topbar.exe", ["start", "state=picker"], "--render-panel"),
    # quick settings with the Dark style tile picked up and carried most of the way to the second slot
    ("quick-drag", "topbar.exe", ["quick", "floating", "drag=5,1,0.55"], "--render-panel"),
    # the compact Start, a card over the bar
    ("start-compact", "topbar.exe", ["start", "view=compact", "state=all", "floating", "whole", "wall={wall}", "width=1280", "height=800"], "--render-panel"),
    # the screenshot picker over its made-up desktop, the region marked up
    ("shot", "topbar.exe", ["shot-marks"], "--render-panel"),
    # whole screens on one of the demo's wallpapers ({wall}: dark and light): the Win+V card, the calendar with made-up events next
    # to the clock, the screenshot settings, and the glass dock under its own settings page (`whole` comes before `dock`)
    ("clipboard", "topbar.exe", ["clipboard", "state=three", "floating", "whole", "wall={wall}", "width=960", "height=600", "apps=5"], "--render-panel"),
    ("calendar", "topbar.exe", ["calendar", "cal=on", "notes=empty", "floating", "whole", "wall={wall}", "width=1280", "height=800"], "--render-panel"),
    # the bar's settings: what the bar shows, the screenshots, the glass
    ("bar", "topbar.exe", ["settings:items", "floating", "whole", "wall={wall}", *SET], "--render-panel"),
    ("shot-settings", "topbar.exe", ["settings:shot", "floating", "whole", "wall={wall}", *SET], "--render-panel"),
    ("glass", "topbar.exe", ["settings:glass", "whole", "dock", "glass", "gl=on", "wall=sea", *SET], "--render-panel"),
    # blocks on the left, htop taking the right-hand pane of a split
    ("term-split", "rs-term.exe", ["state=split-live"], "--render"),
    ("explorer-images", "rust-explorer.exe", ["state=images"], "--render"),
    # search results with the chips that pick the folder, its drive or the whole PC
    ("explorer-search", "rust-explorer.exe", ["state=search"], "--render"),
    # a copy under way: its panel with the speed, the time left, Pause and Cancel
    ("explorer-copy", "rust-explorer.exe", ["state=copy-details"], "--render"),
    ("settings-live", "rust-settings.exe", ["state=live-plays"], "--render"),
    ("settings-keys", "rust-settings.exe", ["state=keys-rows"], "--render"),
    ("settings-security", "rust-settings.exe", ["state=security"], "--render"),
    ("settings-bt", "rust-settings.exe", ["state=bluetooth"], "--render"),
    ("tm-processes", "rtaskmgr-win32.exe", ["state=processes"], "--render"),
    ("tm-speed", "rtaskmgr-win32.exe", ["state=speed"], "--render"),
    ("disk-drive-map", "winrust-disk.exe", ["state=drive-map"], "--render"),
    ("photo-landscape", "photoview.exe", ["state=landscape"], "--render"),
    # paused on a subtitle, the folder's queue open at the side
    ("video-queue", "videoview.exe", ["state=queue"], "--render"),
    # the Windows tools that take Windows' programs' places: the System log with an error open, the disks drawn to scale
    ("events-system", "rs-events.exe", ["state=system"], "--render"),
    ("diskmgmt-data", "rs-diskmgmt.exe", ["state=data"], "--render"),
    # the installer with its "Windows tools" group scrolled into view, Notepad in the preview
    ("installer-tools", r"examples\installer-ui.exe", ["state=tools"], "--render"),
]

# feature pictures that are one app window: picture name -> render name
WINDOWS = {
    "terminal": "term-split",
    "explorer": "explorer-images",
    "settings": "settings-bt",
    "explorer-search": "explorer-search",
    "explorer-copy": "explorer-copy",
    "wallpapers": "settings-live",
    "shortcuts": "settings-keys",
    "security": "settings-security",
    "taskmgr": "tm-processes",
    "taskmgr-speed": "tm-speed",
    "disk": "disk-drive-map",
    "events": "events-system",
    "diskmgmt": "diskmgmt-data",
    "photos": "photo-landscape",
    "video": "video-queue",
    "installer": "installer-tools",
}


# feature pictures that are the whole screen of a frame (the picture's name is the render's)
SCREENS = ("start-compact", "bar", "clipboard", "calendar", "shot-settings", "glass")


def render_all(bin_dir: Path, shots: Path):
    # settings folders of their own: no picture shows, or writes to, what this PC's user has set
    own = shots / "settings"
    own.mkdir(exist_ok=True)
    env = {**os.environ, **{k: str(own) for k in ("ProgramData", "APPDATA", "LOCALAPPDATA")}}
    for name, exe, args, flag in RENDERS:
        for sfx, extra in (("", []), ("-light", ["light"])):
            out = shots / f"{name}{sfx}.png"
            at = [x.replace("{wall}", "sea" if sfx else "main") for x in args]
            subprocess.run([str(bin_dir / exe), flag, str(out), *at, f"scale={SCALE}", *extra], check=True, env=env)
            if not out.is_file():
                raise SystemExit(f"{exe} drew nothing for {name}{sfx}")


def window_box(im: Image.Image, thresh: int = 10):
    """Bounding box of the pixels that differ from the stage colour (the top-left pixel)."""
    rgb = im.convert("RGB")
    stage = Image.new("RGB", rgb.size, rgb.getpixel((2, 2)))
    diff = ImageChops.difference(rgb, stage).convert("L").point(lambda v: 255 if v > thresh else 0)
    return diff.getbbox()


def rounded_mask(size, radius):
    m = Image.new("L", size, 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, size[0] - 1, size[1] - 1), radius=radius, fill=255)
    return m


def rounded(im: Image.Image, radius: int) -> Image.Image:
    im = im.convert("RGBA")
    im.putalpha(ImageChops.multiply(im.getchannel("A"), rounded_mask(im.size, radius)))
    return im


def cut_window(path: Path) -> Image.Image:
    """The window of a render, RGBA, with rounded transparent corners."""
    im = Image.open(path).convert("RGBA")
    box = window_box(im)
    if box is None:
        raise SystemExit(f"{path.name}: nothing but the stage")
    return rounded(im.crop(box), RADIUS)


def near_stage(p, tol=6):
    return max(abs(p[i] - STAGE[i]) for i in range(3)) <= tol


def stage_run(rgb: Image.Image, x: int, y: int, dx: int, dy: int, n: int = 4) -> bool:
    """`n` pixels in a row from (x, y) on, one step (dx, dy) apart, are all the stage."""
    w, h = rgb.size
    return all(0 <= x + dx * k < w and 0 <= y + dy * k < h and near_stage(rgb.getpixel((x + dx * k, y + dy * k))) for k in range(n))


def find_panel(rgb: Image.Image, right: bool):
    """The box of the panel in a `--render-panel` frame (the panels open at the bar's right end, the gear's at its left). Down a
    column inside the panel to its first pixel that is not the stage and on to where the stage begins again; then along a row
    near its top and one near its bottom to where the stage begins on each side (the made-up desktop's lit windows stand next to
    the panel on some rows, the narrowest box is the panel's)."""
    w, h = rgb.size
    x = w - round(40 * SCALE) if right else round(40 * SCALE)
    top = next(y for y in range(h) if not near_stage(rgb.getpixel((x, y))))
    bottom = next(y for y in range(top, h) if stage_run(rgb, x, y, 0, 1, 6))
    lefts, rights = [], []
    for y in (top + round(24 * SCALE), bottom - round(24 * SCALE)):
        lefts.append(next(l for l in range(x, -1, -1) if l == 0 or stage_run(rgb, l - 1, y, -1, 0)))
        rights.append(next(r for r in range(x, w + 1) if r == w or stage_run(rgb, r, y, 1, 0)))
    return max(lefts), top, min(rights), bottom


def find_bar(rgb: Image.Image, below: int):
    """The box of the floating bar under a panel: what differs from the stage by more than its shadow does."""
    w, h = rgb.size
    strip = rgb.crop((0, below, w, h))
    stage = Image.new("RGB", strip.size, STAGE)
    diff = ImageChops.difference(strip, stage).convert("L").point(lambda v: 255 if v > 12 else 0)
    l, t, r, b = diff.getbbox()
    return l, below + t, r, below + b


def with_shadow(win: Image.Image, blur: int = 28, offset=(0, 18), opacity: int = 120, pad: int = 64) -> Image.Image:
    """`win` on a transparent canvas with a soft drop shadow under it."""
    canvas = Image.new("RGBA", (win.width + pad * 2, win.height + pad * 2), (0, 0, 0, 0))
    alpha = Image.new("L", canvas.size, 0)
    alpha.paste(win.getchannel("A").point(lambda v: v * opacity // 255), (pad + offset[0], pad + offset[1]))
    shadow = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    shadow.putalpha(alpha.filter(ImageFilter.GaussianBlur(blur)))
    canvas = Image.alpha_composite(canvas, shadow)
    canvas.alpha_composite(win, (pad, pad))
    return canvas


def wallpaper(size, light: bool) -> Image.Image:
    """An 'obsidian' backdrop: near-black (or soft grey) with a teal glow low left and an indigo one high right."""
    w, h = size
    base = (238, 240, 245) if light else (6, 8, 14)
    glow = Image.new("RGB", size, base)
    d = ImageDraw.Draw(glow)
    d.ellipse((-w * 0.25, h * 0.35, w * 0.55, h * 1.45), fill=(120, 214, 196) if light else (38, 150, 132))
    d.ellipse((w * 0.45, -h * 0.55, w * 1.3, h * 0.55), fill=(168, 176, 255) if light else (70, 64, 190))
    glow = glow.filter(ImageFilter.GaussianBlur(w // 7))
    return Image.blend(Image.new("RGB", size, base), glow, 0.55 if light else 0.6)


def save(im: Image.Image, out: Path, name: str, width: int):
    if im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    path = out / f"{name}.webp"
    im.save(path, "WEBP", quality=86, method=6)
    print(f"{path.relative_to(ROOT) if path.is_relative_to(ROOT) else path}  {im.size[0]}x{im.size[1]}  {path.stat().st_size // 1024} KB")


def shadow_opacity(light: bool) -> int:
    return 80 if light else 160


def feature(subject: Image.Image, light: bool, margin: int = 64) -> Image.Image:
    """`subject` (RGBA) centred on the backdrop of the feature table, as large as the margins let it be (never enlarged), with
    its shadow; the backdrop's own corners rounded."""
    W, H = FEATURE
    bg = wallpaper(FEATURE, light).convert("RGBA")
    k = min((W - 2 * margin) / subject.width, (H - 2 * margin) / subject.height)
    if k < 1:
        subject = subject.resize((round(subject.width * k), round(subject.height * k)), Image.LANCZOS)
    pad = 64
    shot = with_shadow(subject, opacity=shadow_opacity(light), pad=pad)
    bg.alpha_composite(shot, ((W - shot.width) // 2, (H - shot.height) // 2 + 4))
    return rounded(bg, 28)


def hero(shots: Path, out: Path, light: bool):
    """The Start launcher of the made-up machine over the whole screen, the bar under it: the screen's corners rounded, a soft
    shadow, nothing behind (the page is the backdrop)."""
    sfx = "-light" if light else ""
    screen = rounded(Image.open(shots / f"start-default{sfx}.png"), 30)
    save(with_shadow(screen, blur=34, offset=(0, 20), opacity=70 if light else 150, pad=72), out, f"hero{sfx}", 1920)


def start(shots: Path, out: Path, light: bool):
    """The launcher's middle, zoomed: choosing the apps of a tab of your own, the grid and the field above it (16:10 of the
    screen, 960 x 600 DIPs)."""
    sfx = "-light" if light else ""
    im = Image.open(shots / f"start-picker{sfx}.png").convert("RGBA")
    s = SCALE
    crop = im.crop((round(240 * s), round(160 * s), round(1200 * s), round(760 * s)))
    save(feature(rounded(crop, RADIUS), light), out, f"start{sfx}", FEATURE_W)


def screen(shots: Path, out: Path, light: bool, render: str, name: str):
    """A frame that is a whole made-up screen."""
    sfx = "-light" if light else ""
    save(feature(rounded(Image.open(shots / f"{render}{sfx}.png"), RADIUS), light), out, f"{name}{sfx}", FEATURE_W)


def corner(shots: Path, out: Path, light: bool, render: str, name: str, right: bool, panel_radius: int):
    """A panel over the floating bar, as in the corner of a screen: the panel and the bar are cut from their frame, put back
    where they were on the backdrop with their shadows redrawn, and the corner of 16:10 that holds the panel is kept."""
    sfx = "-light" if light else ""
    im = Image.open(shots / f"{render}{sfx}.png").convert("RGBA")
    rgb = im.convert("RGB")
    l, t, r, b = find_panel(rgb, right)
    bl, bt, br, bb = find_bar(rgb, b + 2)
    W, H = im.size
    scene = wallpaper((W, H), light).convert("RGBA")
    pad = 64
    bar = rounded(im.crop((bl, bt, br, bb)), RADIUS)
    scene.alpha_composite(with_shadow(bar, blur=18, offset=(0, 8), opacity=shadow_opacity(light), pad=pad), (bl - pad, bt - pad))
    panel = rounded(im.crop((l, t, r, b)), panel_radius)
    scene.alpha_composite(with_shadow(panel, blur=40, offset=(0, 24), opacity=shadow_opacity(light), pad=pad), (l - pad, t - pad))
    top = max(0, t - round(28 * SCALE))
    ch = H - top
    cw = min(W, round(ch * FEATURE[0] / FEATURE[1]))
    x0 = W - cw if right else 0
    save(rounded(scene.crop((x0, top, x0 + cw, H)).resize(FEATURE, Image.LANCZOS), 28), out, f"{name}{sfx}", FEATURE_W)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", type=Path, default=ROOT / "target" / "release", help="where the built exes are")
    ap.add_argument("--out", type=Path, default=ROOT / "docs" / "screenshots", help="where the WebP pictures go")
    ap.add_argument("--keep", type=Path, help="also keep the raw PNG frames here")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="winrust-shots-") as tmp:
        shots = a.keep or Path(tmp)
        shots.mkdir(parents=True, exist_ok=True)
        render_all(a.bin, shots)
        for light in (False, True):
            hero(shots, a.out, light)
            start(shots, a.out, light)
            corner(shots, a.out, light, "quick-drag", "quick", right=True, panel_radius=PANEL_RADIUS)
            screen(shots, a.out, light, "shot", "capture")
            for name in SCREENS:
                screen(shots, a.out, light, name, name)
            sfx = "-light" if light else ""
            for name, src in WINDOWS.items():
                save(feature(cut_window(shots / f"{src}{sfx}.png"), light), a.out, f"{name}{sfx}", FEATURE_W)


if __name__ == "__main__":
    main()
