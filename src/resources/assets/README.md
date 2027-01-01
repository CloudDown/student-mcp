# Icons

`app-icon-source.webp` is the mascot source for the student-mcp icons: the
3D Milo render used on the site, copied from
`website/assets/masquotte/milo-sourire.webp` (also `diplome.webp`). Its
transparent background and strong colors keep the mark clear on light and dark
surfaces.

- `app-icon.png`: 256 × 256, for the README, installers, and larger displays.
- `app-icon-64.png`: 64 × 64, for the local web UI and compact uses.
- `app-icon-64.rgba`: the same 64 × 64 artwork as straight RGBA, for Linux/Windows trays.
- `app-icon-template-64.png` / `.rgba`: monochrome macOS menu-bar template and
  raw tray pixels; the dark eyes and smile are cut out of the alpha silhouette
  so the system tint preserves Milo’s expression in either theme.
- `app-icon.svg`, `app-icon-template.svg`: SVG wrappers that
  reference the generated PNGs for preview and compatibility.
- `website/assets/favicon-64.png` and `website/assets/apple-touch-icon.png`:
  browser-tab and home-screen icons generated from the same source.

Regenerate these assets with `python3 tools/render-icons.py` (requires
ImageMagick 7). PNG metadata is stripped and compression is lossless. No image
renderer is needed at build time or runtime.

The home guide uses `livres.webp` and `crayon.webp` from `website/assets/`,
resized with `magick INPUT -resize 220x220 -quality 91 OUTPUT` for offline use.

`moodle-icon.png` is the square app symbol from
[Simple Icons](https://simpleicons.org/) (CC0), downloaded on 2026-10-18:

- https://cdn.jsdelivr.net/npm/simple-icons@latest/icons/moodle.svg

Rasterized at 256 × 256 with an orange fill. The brands and trademarks belong
to their respective owners. These symbols identify the connected services;
they do not imply endorsement.

`omnivox-icon.png` is the official Omnivox product mark from Skytech's site,
downloaded on 2026-10-22 and rasterized at 256 × 256:

https://skytech.com/assets/products/omnivox/icons/iconeOmnivox.svg

The Omnivox brand belongs to Skytech Communications; its use here identifies
the service only.

`brightspace-icon.png` is the Brightspace favicon from D2L's official CDN,
downloaded on 2026-10-20 and rasterized at 256 × 256:
https://s.brightspace.com/lib/branding/1.0.0/brightspace/favicon.ico
The Brightspace brand belongs to D2L; its use here identifies the service only.

`canvas-icon.png` is the square app symbol from
[Simple Icons](https://simpleicons.org/) (CC0), downloaded on 2026-11-04:
https://cdn.jsdelivr.net/npm/simple-icons@15.4.0/icons/canvas.svg
Rasterized at 256 × 256 with Canvas red `#E72429`. The Canvas brand belongs
to Instructure; its use here identifies the service only.

`ecoledirecte-icon.png` is the official Mon EcoleDirecte mobile app icon
(Aplim) from the Apple App Store listing (`id1296851886`), resized to
256 × 256. The EcoleDirecte brand belongs to Aplim; its use here identifies
the service only.

`pronote-icon.png` is the official PRONOTE mobile app icon (Index Éducation)
from the Apple App Store listing (`id1138223804`), resized to 256 × 256. The
official logo source is also published at
https://www.index-education.com/contenu/img/fr/PRONOTE.svg. The PRONOTE brand
belongs to Index Éducation / Docaposte; its use here identifies the service
only. `banner-ecoledirecte.webp` and `banner-pronote.webp` place those official
marks on locally drawn decorative backgrounds in the app's service banner
style.

`claude-icon.png`, `chatgpt-icon.png` and `gemini-icon.png` are the square app
symbols from [Simple Icons](https://simpleicons.org/) (CC0), downloaded on
2026-11-08 from simple-icons@13:

- https://cdn.jsdelivr.net/npm/simple-icons@13/icons/claude.svg
- https://cdn.jsdelivr.net/npm/simple-icons@13/icons/openai.svg
- https://cdn.jsdelivr.net/npm/simple-icons@13/icons/googlegemini.svg

Rasterized at 128 × 128: Claude in terracotta `#D97757`, OpenAI in `#0D0D0D`,
Gemini with a blue-to-purple gradient (`#4E8CFF` → `#9B72CB` → `#D96570`).
The brands belong to Anthropic, OpenAI and Google; their use identifies the
assistants the link can be pasted into, without implying endorsement.

`grok-icon.png` is the xAI Grok mark used by the assistant switcher. The Grok
brand belongs to xAI.

`local-*.png` are the logos shown for locally detected assistants, downloaded
from each vendor and normalized to 128 × 128 (artwork fitted to 112 px,
transparent margin, metadata stripped). Claude Desktop, Codex and Gemini CLI
reuse `claude-icon.png`, `chatgpt-icon.png` and `gemini-icon.png`:

- claude-code: https://unpkg.com/@lobehub/icons-static-png@latest/light/claudecode-color.png (Claw'd mark, LobeHub icon set, 2026-11-10)
- opencode: https://opencode.ai/favicon.svg
- cursor: https://cursor.com/marketing-static/icon-192x192-light.png
- vscode: https://code.visualstudio.com/assets/apple-touch-icon.png
- windsurf: https://windsurf.com/favicon.svg
- qwen: https://qwen.ai (Alibaba CDN favicon, 80 × 80 source)
- pi: https://pi.dev/favicon.svg
- omp: https://omp.sh/favicon.png
- kiro: https://kiro.dev/icon.svg
- amp: https://ampcode.com/app-icon.svg (press kit)
- crush: crop of https://stuff.charm.sh/crush/charm-crush.png
- devin: https://devin.ai/icon.png
- t3code: https://raw.githubusercontent.com/pingdotgg/t3code/main/assets/prod/t3-black-web-icon-512x512.png

These marks belong to their respective owners and only identify the app that
student-mcp can configure.

# Assistant setup guides

## Recorded guides

ChatGPT, Claude, Grok and Gemini each use three real, silent 1920 × 1080
H.264 videos with matching PNG posters. The files are embedded from
`guides/guide-{chatgpt,claude,grok,gemini}-{menu,form,chat}.mp4` and `.png`.
The guides show fictional `student-mcp` details and example links; never record
real school credentials or real MCP links. The Claude recording uses the French
interface. The videos and posters are provided recordings, not rendered mockups.

`grok-icon.png` is the official Grok app icon from
https://grok.com/images/android-chrome-192x192.png, resized to 128 × 128.
It identifies the assistant only; the brand remains its owner's property.
Grok instructions were checked against https://docs.x.ai/grok/connectors
and the signed-in Helium interface on 2026-11-08. Brand names and control
labels in the guide follow those interfaces; the products and brands remain
their owners' property. Refresh a capture whenever a vendor renames a control.

`tools/test-assistant-guides.mjs` checks the four assistant guides at phone,
tablet and desktop widths, using fixture accounts and example URLs only.
Set `STUDENT_MCP_GUIDE_SCREENS` to save local screenshots for visual review.
