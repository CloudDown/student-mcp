"""Save the current website in a new version-N directory, sharing its media."""
import argparse
from pathlib import Path
import re
import shutil

site = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("number", type=int, help="New version number")
parser.add_argument("--palette-only", action="store_true", help="Reuse the current site.css and site.js")
args = parser.parse_args()
number = args.number
folder = site / f"version-{number}"
page = folder / "index.html"
if number < 1 or page.exists():
    parser.error("Choose a positive version number with no existing index.html")
if not args.palette_only and any((folder / name).exists() for name in ("site.css", "site.js")):
    parser.error("Refusing to overwrite an existing layout or script")

html = (site / "index.html").read_text(encoding="utf-8")
active = re.search(r'id="palette" href="(version-\d+/palette\.css)"', html)
if not active:
    parser.error("No active palette in website/index.html")
folder.mkdir(exist_ok=True)
palette = folder / "palette.css"
if not palette.exists():
    shutil.copyfile(site / active[1], palette)
banner = re.search(r"--banner:\s*(#[0-9a-fA-F]{6});", palette.read_text(encoding="utf-8"))
if not banner:
    parser.error(f"Expected --banner: #rrggbb; in {palette}")

# Keep fragment links local to this copy, including when opened via file://.
html = re.sub(r'((?:href|src|poster)=")assets/', r"\1../assets/", html)
for attr, source in re.findall(r'((?:href|src)=")((?:version-\d+/)?site\.(?:css|js))(?=[?"])', html):
    if args.palette_only:
        target = "../" + source
    else:
        target = Path(source).name
        shutil.copyfile(site / source, folder / target)
    html = html.replace(attr + source, attr + target)
html = html.replace(active[1], "palette.css")
html = re.sub(r'<meta name="theme-color" content="[^"]+">', f'<meta name="theme-color" content="{banner[1]}">', html)
html = html.replace("<title>", f'<meta name="robots" content="noindex">\n  <title>V{number} · ')
with page.open("x", encoding="utf-8") as output:
    output.write(html)
print(page.relative_to(site.parent))
