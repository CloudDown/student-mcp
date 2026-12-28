<h1 align="center">student-mcp</h1>
<p align="center">
  <img src="src/resources/assets/app-icon.png" width="72" alt="student-mcp app icon">
</p>
<p align="center">Ask your AI about your courses, deadlines, grades and files — without typing your school password into the chat.</p>

## Install

- **Windows** — [student-mcp-setup.exe](https://github.com/CloudDown/student-mcp/releases/latest/download/student-mcp-setup.exe). Keep **Open student-mcp** selected.
- **macOS** — [student-mcp.dmg](https://github.com/CloudDown/student-mcp/releases/latest/download/student-mcp.dmg). Open it, run **Install student-mcp**, then **Install and open**.
- **Linux** — `curl -fsSL https://raw.githubusercontent.com/CloudDown/student-mcp/main/tools/packaging/install.sh | bash`

The builds are unsigned, so Windows or macOS may warn. Do not turn off system protections. On macOS, open the app once, then allow it in **System Settings → Privacy & Security → Open Anyway**. If macOS reports malware or damage, stop.

## 1. Connect your school

<p align="center"><img src="tools/screens/home.png" width="100%" alt="Milo asks where you study, with a school search field" /></p>

Choose your school by name. Sign in and complete any verification in the browser window that opens. If your school is missing, choose **My school isn’t listed**, select a platform, enter your school’s address and select **Sign in**.

<p align="center"><img src="tools/screens/moodle.png" width="100%" alt="Moodle with Université de Montréal selected and the Sign in button" /></p>

Name each account and switch on the ones your assistant may use. Several accounts per platform are fine; one link serves them all.

<p align="center"><img src="tools/screens/profile.png" width="100%" alt="Moodle account named Léa, with assistant access switch and account controls" /></p>

<p align="center"><img src="tools/screens/omnivox.png" width="100%" alt="School search on the Omnivox sign-in page" /></p>

## 2. Choose your assistant

Select an installed app and **Confirm setup**, or select a website and follow its video guide. Local apps need no public link.

<p align="center"><img src="tools/screens/assistant.png" width="100%" alt="Web assistants and detected applications on the same screen" /></p>

For a website, select **Enable web access**, then **Copy link** in the guide. Paste it only in the assistant's connector settings. Anyone with this secret link can use your enabled tools.

<p align="center"><img src="tools/screens/link.png" width="100%" alt="Local and public link cards with copy buttons; URLs are fictitious examples" /></p>

| Assistant | Where |
|---|---|
| Claude | Settings → Connectors → custom connector. OAuth? **Continue anyway**. |
| ChatGPT | Plugins → custom MCP server, no authentication. |
| Grok | [Grok](https://grok.com/) → + → Connectors → Manage connectors → Custom. |
| Gemini | Connectors → + Custom. Eligible accounts and regions only. |
| OpenCode | MCP settings, or stdio: `student-mcp`. |

## 3. Try a question

Copy the suggested question into a new conversation. Keep this computer awake. The check responds to a successful tool call from any connected assistant. You can close the settings tab; student-mcp stays in the tray.

<p align="center"><img src="tools/screens/question.png" width="100%" alt="Copy a question about assignments due this week" /></p>

## Privacy

School passwords are not stored. The public link is a secret, and the `srv.us` relay can read traffic. Moodle metadata is cached privately for 15 minutes, without file bytes. MCP requests are logged locally with redacted paths. Run `student-mcp logs` to see tool calls, Moodle requests and file deliveries.

Guide, changes and maintenance: [tools/GUIDE.md](tools/GUIDE.md) · [CHANGELOG.md](CHANGELOG.md) · MIT code, [GPL-3.0+ Moodle catalogue](src/services/moodle/catalog/LICENSE.md).
