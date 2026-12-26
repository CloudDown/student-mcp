#!/usr/bin/env python3
"""Rebuild bundled app, tray, and website icons. Requires ImageMagick 7."""
import pathlib
import shutil
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "src/resources/assets"
WEBSITE = ROOT / "website/assets"
SOURCE = ASSETS / "app-icon-source.webp"
CONTENT_RATIO = 0.92


def magick(*args, input=None):
    return subprocess.run(
        ["magick", *map(str, args)],
        input=input,
        check=True,
        capture_output=True,
    ).stdout


def rasterize(source, size, destination, background=None):
    content = round(size * CONTENT_RATIO)
    args = [source, "-filter", "Lanczos", "-resize", f"{content}x{content}"]
    if background:
        args += ["-background", background, "-gravity", "center", "-extent", f"{size}x{size}",
                 "-alpha", "remove", "-alpha", "off"]
    else:
        args += ["-background", "none", "-gravity", "center", "-extent", f"{size}x{size}"]
    magick(*args, "-strip", "-define", "png:compression-level=9", destination)


def rgba(png, destination):
    pixels = magick(png, "-depth", "8", "rgba:-")
    if len(pixels) != 64 * 64 * 4:
        raise ValueError(f"Expected a 64×64 RGBA tray icon: {png}")
    destination.write_bytes(pixels)


def render_template(destination):
    with tempfile.TemporaryDirectory() as temporary:
        tmp = pathlib.Path(temporary)
        source = tmp / "source.png"
        alpha = tmp / "alpha.png"
        bright = tmp / "bright.png"
        mask = tmp / "mask.png"
        high = tmp / "template.png"
        rasterize(SOURCE, 512, source)
        magick(source, "-alpha", "extract", alpha)
        # Keep the face and cap solid, but cut out the dark eyes and smile so the
        # macOS menu-bar tint still shows Milo's expression in either theme.
        magick(
            source, "-colorspace", "gray", "-blur", "0x4", "-threshold", "42%",
            "-fill", "white", "-draw", "rectangle 0,0 512,265",
            "-fill", "white", "-draw", "rectangle 0,0 205,512",
            "-fill", "white", "-draw", "rectangle 415,0 512,512",
            "-alpha", "off", bright,
        )
        magick(alpha, bright, "-alpha", "off", "-compose", "Multiply", "-composite", mask)
        magick(
            "-size", "512x512", "xc:black", mask, "-alpha", "off",
            "-compose", "CopyOpacity", "-composite",
            "-colorspace", "sRGB", "-type", "TrueColorAlpha", f"PNG32:{high}",
        )
        magick(
            high, "-filter", "Lanczos", "-resize", "64x64",
            "-strip", "-define", "png:compression-level=9", destination,
        )


def svg_wrapper(source, size, title, destination):
    destination.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" '
        f'viewBox="0 0 {size} {size}">\n'
        f'  <title>{title}</title>\n'
        f'  <image width="{size}" height="{size}" href="{source}"/>\n'
        f'</svg>\n',
        encoding="utf-8",
    )


def main():
    if shutil.which("magick") is None:
        raise SystemExit("Missing magick; install ImageMagick 7.")
    if not SOURCE.exists():
        raise SystemExit(f"Missing mascot source: {SOURCE}")
    for size, filename in ((256, "app-icon.png"), (64, "app-icon-64.png")):
        rasterize(SOURCE, size, ASSETS / filename)
    rgba(ASSETS / "app-icon-64.png", ASSETS / "app-icon-64.rgba")
    render_template(ASSETS / "app-icon-template-64.png")
    rgba(ASSETS / "app-icon-template-64.png", ASSETS / "app-icon-template-64.rgba")
    svg_wrapper("app-icon.png", 256, "student-mcp — Milo", ASSETS / "app-icon.svg")
    svg_wrapper("app-icon-template-64.png", 64, "student-mcp — macOS menu bar template",
                ASSETS / "app-icon-template.svg")
    shutil.copyfile(ASSETS / "app-icon-64.png", WEBSITE / "favicon-64.png")
    rasterize(SOURCE, 180, WEBSITE / "apple-touch-icon.png", background="#ffda43")


if __name__ == "__main__":
    main()
