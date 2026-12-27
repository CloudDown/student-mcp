//! Bounded, read-only discovery. Never launch an assistant or crawl the disk.

use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Json,
    Jsonc,
    OpenCode,
    Toml,
    Yaml,
    Cordis,
}

pub(super) struct Assistant {
    pub id: &'static str,
    pub name: &'static str,
    pub format: Format,
    config: &'static str,
    commands: &'static [&'static str],
    marker: &'static str,
    apps: &'static [&'static str],
    windows_apps: &'static [&'static str],
}

impl Assistant {
    pub fn servers_path(&self) -> &'static [&'static str] {
        match self.id {
            "amp" => &["amp.mcpServers"],
            "crush" | "kilo" => &["mcp"],
            "opencode" | "openclaw" => &["mcp", "servers"],
            "hermes" => &["mcp_servers"],
            _ => &["mcpServers"],
        }
    }
}

pub(super) const ASSISTANTS: &[Assistant] = &[
    Assistant {
        id: "claude",
        name: "Claude Desktop",
        format: Format::Json,
        config: "Claude/claude_desktop_config.json",
        commands: &["claude-desktop"],
        marker: "",
        apps: &["Claude"],
        windows_apps: &["AnthropicClaude/claude.exe"],
    },
    Assistant {
        id: "claude-code",
        name: "Claude Code",
        format: Format::Json,
        config: ".claude.json",
        commands: &["claude"],
        marker: ".claude",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "codex",
        name: "Codex / ChatGPT Desktop",
        format: Format::Toml,
        config: ".codex/config.toml",
        commands: &["codex"],
        marker: ".codex",
        apps: &["ChatGPT"],
        windows_apps: &["ChatGPT/ChatGPT.exe", "ChatGPT.exe"],
    },
    Assistant {
        id: "gemini",
        name: "Gemini CLI",
        format: Format::Json,
        config: ".gemini/settings.json",
        commands: &["gemini"],
        marker: ".gemini",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "opencode",
        name: "OpenCode",
        format: Format::OpenCode,
        config: "opencode/opencode.json",
        commands: &["opencode", "opencode-desktop"],
        marker: ".opencode",
        apps: &["OpenCode"],
        windows_apps: &[
            "opencode-desktop/opencode.exe",
            "opencode-desktop/opencode-desktop.exe",
            "OpenCode/OpenCode.exe",
        ],
    },
    Assistant {
        id: "cursor",
        name: "Cursor / Cursor CLI",
        format: Format::Json,
        config: ".cursor/mcp.json",
        commands: &["cursor", "cursor-agent"],
        marker: ".cursor",
        apps: &["Cursor"],
        windows_apps: &["cursor/Cursor.exe"],
    },
    Assistant {
        id: "grok-build",
        name: "Grok Build (CLI)",
        format: Format::Toml,
        config: ".grok/config.toml",
        commands: &["grok"],
        marker: ".grok",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "omp",
        name: "Oh My Pi",
        format: Format::Json,
        config: ".omp/agent/mcp.json",
        commands: &["omp"],
        marker: ".omp",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "vscode",
        name: "GitHub Copilot / VS Code",
        format: Format::Json,
        config: ".copilot/mcp-config.json",
        commands: &["copilot", "code", "code-insiders"],
        marker: ".vscode",
        apps: &["Visual Studio Code"],
        windows_apps: &["Microsoft VS Code/Code.exe"],
    },
    Assistant {
        id: "windsurf",
        name: "Windsurf",
        format: Format::Json,
        config: ".codeium/windsurf/mcp_config.json",
        commands: &["windsurf"],
        marker: ".codeium/windsurf",
        apps: &["Windsurf"],
        windows_apps: &["Windsurf/Windsurf.exe"],
    },
    // Omarchy's current default-agent catalogue is a discovery reference, not
    // a reason to copy its launch flags or disable tool approval policies.
    Assistant {
        id: "pi",
        name: "Pi",
        format: Format::Jsonc,
        config: ".pi/agent/mcp.json",
        commands: &["pi"],
        marker: ".pi/agent",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "qwen",
        name: "Qwen Code",
        format: Format::Json,
        config: ".qwen/settings.json",
        commands: &["qwen"],
        marker: ".qwen",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "kiro",
        name: "Kiro / Kiro CLI",
        format: Format::Json,
        config: ".kiro/settings/mcp.json",
        commands: &["kiro-cli", "kiro"],
        marker: ".kiro",
        apps: &["Kiro"],
        windows_apps: &["Kiro/Kiro.exe"],
    },
    Assistant {
        id: "amp",
        name: "Amp",
        format: Format::Jsonc,
        config: "amp/settings.json",
        commands: &["amp"],
        marker: "",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "crush",
        name: "Crush",
        format: Format::Json,
        config: "crush/crush.json",
        commands: &["crush"],
        marker: "",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "devin",
        name: "Devin CLI",
        format: Format::Json,
        config: "devin/mcp_config.json",
        commands: &["devin"],
        marker: ".devin",
        apps: &["Devin"],
        windows_apps: &["Devin/Devin.exe"],
    },
    Assistant {
        id: "hermes",
        name: "Hermes Agent / Desktop",
        format: Format::Yaml,
        config: ".hermes/config.yaml",
        commands: &["hermes", "hermes-desktop"],
        marker: "",
        apps: &["Hermes Agent", "Hermes"],
        windows_apps: &["Hermes Agent/Hermes Agent.exe", "Hermes/Hermes.exe"],
    },
    Assistant {
        id: "antigravity",
        name: "Google Antigravity",
        format: Format::Json,
        config: ".gemini/config/mcp_config.json",
        commands: &["agy", "antigravity"],
        marker: ".gemini/antigravity-cli",
        apps: &["Antigravity"],
        windows_apps: &[
            "Antigravity/Antigravity.exe",
            "Google/Antigravity/Antigravity.exe",
        ],
    },
    Assistant {
        id: "command-code",
        name: "Command Code",
        format: Format::Json,
        config: ".commandcode/mcp.json",
        commands: &["commandcode", "command-code", "cmdc", "cmd"],
        marker: ".commandcode",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "kilo",
        name: "Kilo Code (CLI)",
        format: Format::Jsonc,
        config: "kilo/kilo.json",
        commands: &["kilo", "kilocode"],
        marker: "",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "kimi",
        name: "Kimi Code (CLI)",
        format: Format::Json,
        config: ".kimi-code/mcp.json",
        commands: &["kimi"],
        marker: ".kimi-code",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "openclaw",
        name: "OpenClaw",
        format: Format::Jsonc,
        config: ".openclaw/openclaw.json",
        commands: &["openclaw"],
        marker: "",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "ori",
        name: "Ori (OpenRouter)",
        format: Format::Json,
        config: ".ori/mcp.json",
        commands: &["ori"],
        marker: ".ori",
        apps: &["Ori"],
        windows_apps: &[],
    },
    Assistant {
        id: "minimax-code",
        name: "MiniMax Code",
        format: Format::Json,
        config: ".minimax/mcp.json",
        commands: &["mcode"],
        marker: "",
        apps: &["MiniMax Code"],
        windows_apps: &["MiniMax Code/MiniMax Code.exe"],
    },
    Assistant {
        id: "deepseek-harness",
        name: "DeepSeek Harness",
        format: Format::Cordis,
        config: ".dsh/cordis.patch.yml",
        commands: &["dsh"],
        marker: "",
        apps: &[],
        windows_apps: &[],
    },
    Assistant {
        id: "muse",
        name: "Muse Code (Meta)",
        format: Format::Json,
        config: "muse/settings.json",
        commands: &["muse"],
        marker: "",
        apps: &[],
        windows_apps: &["muse/muse.cmd"],
    },
    Assistant {
        id: "t3code",
        name: "T3 Code",
        format: Format::Json,
        config: ".t3/userdata/settings.json",
        commands: &["t3", "t3code"],
        marker: ".t3/userdata",
        apps: &["T3 Code", "T3 Code (Beta)", "T3 Code (Nightly)"],
        windows_apps: &[
            "T3 Code/T3 Code.exe",
            "T3 Code (Beta)/T3 Code (Beta).exe",
            "T3 Code (Nightly)/T3 Code (Nightly).exe",
            "t3code/t3code.exe",
        ],
    },
    Assistant {
        id: "freebuff",
        name: "Freebuff",
        format: Format::Json,
        config: ".agents/mcp.json",
        commands: &["freebuff", "freebuff-desktop"],
        marker: "",
        apps: &["Freebuff"],
        windows_apps: &["Freebuff/Freebuff.exe", "Freebuff/freebuff-desktop.exe"],
    },
];

pub(super) fn find(id: &str) -> Result<&'static Assistant, String> {
    ASSISTANTS
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| "This assistant does not support automatic local setup.".into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Linux,
    Macos,
    Windows,
}

impl Platform {
    fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

fn extra_bins(
    home: &Path,
    appdata: Option<&Path>,
    local: Option<&Path>,
    platform: Platform,
) -> Vec<PathBuf> {
    let mut bins = Vec::new();
    for relative in [
        ".local/bin",
        ".bun/bin",
        ".opencode/bin",
        ".cargo/bin",
        ".npm-global/bin",
        ".volta/bin",
        ".minimax-code",
        ".minimax-code/bin",
        ".openclaw/bin",
        ".ori/bin",
        ".local/share/pnpm",
    ] {
        bins.push(home.join(relative));
    }
    match platform {
        Platform::Macos => {
            bins.push(PathBuf::from("/opt/homebrew/bin"));
            bins.push(PathBuf::from("/usr/local/bin"));
        }
        Platform::Linux => {
            bins.push(PathBuf::from("/usr/local/bin"));
            bins.push(PathBuf::from("/snap/bin"));
        }
        Platform::Windows => {}
    }
    if let Some(appdata) = appdata {
        bins.push(appdata.join("npm"));
        if platform == Platform::Windows {
            if let Ok(versions) = std::fs::read_dir(appdata.join("nvm")) {
                for version in versions.take(16).flatten() {
                    bins.push(version.path());
                }
            }
        }
    }
    if platform == Platform::Windows {
        if let Some(local) = local {
            for relative in [
                "pnpm",
                "Volta/bin",
                "Microsoft/WinGet/Links",
                "Microsoft/WindowsApps",
                "hermes/bin",
                "agy/bin",
            ] {
                bins.push(local.join(relative));
            }
            bins.push(home.join("scoop/shims"));
        }
    }
    for root in [
        home.join(".nvm/versions/node"),
        home.join(".local/share/fnm/node-versions"),
    ] {
        if let Ok(versions) = std::fs::read_dir(root) {
            for version in versions.take(16).flatten() {
                for bin in [
                    version.path().join("bin"),
                    version.path().join("installation/bin"),
                ] {
                    if bin.is_dir() {
                        bins.push(bin);
                    }
                }
            }
        }
    }
    bins
}

fn program_roots(
    local: Option<&Path>,
    program_files: Option<&Path>,
    program_files_x86: Option<&Path>,
) -> Vec<PathBuf> {
    let mut programs = Vec::new();
    if let Some(local) = local {
        programs.push(local.join("Programs"));
        programs.push(local.join("Microsoft/WindowsApps"));
        programs.push(local.to_path_buf());
    }
    for path in [program_files, program_files_x86].into_iter().flatten() {
        programs.push(path.to_path_buf());
    }
    programs
}

pub(super) struct Computer {
    pub home: PathBuf,
    pub config: PathBuf,
    pub support: PathBuf,
    pub bins: Vec<PathBuf>,
    pub apps: Vec<PathBuf>,
    pub programs: Vec<PathBuf>,
    pub windows: bool,
    pub overrides: Vec<(&'static str, Result<PathBuf, String>)>,
    pub mise_installs: PathBuf,
}

impl Computer {
    pub fn current() -> Result<Self, String> {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .ok_or("Cannot find your home directory.")?;
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let platform = Platform::current();
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let support = if platform == Platform::Macos {
            home.join("Library/Application Support")
        } else if platform == Platform::Windows {
            appdata
                .clone()
                .ok_or("Cannot find your application configuration directory.")?
        } else {
            config.clone()
        };
        let mut bins: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|paths| {
                std::env::split_paths(&paths)
                    .filter(|p| p.is_absolute())
                    .collect()
            })
            .unwrap_or_default();
        bins.extend(extra_bins(
            &home,
            appdata.as_deref(),
            local.as_deref(),
            platform,
        ));
        let programs = program_roots(
            local.as_deref(),
            std::env::var_os("ProgramFiles")
                .map(PathBuf::from)
                .as_deref(),
            std::env::var_os("ProgramFiles(x86)")
                .map(PathBuf::from)
                .as_deref(),
        );
        let mut overrides = Vec::new();
        for (id, variable, file) in [
            ("codex", "CODEX_HOME", "config.toml"),
            ("vscode", "COPILOT_HOME", "mcp-config.json"),
            ("kimi", "KIMI_CODE_HOME", "mcp.json"),
        ] {
            if let Some(directory) = absolute_env(variable) {
                overrides.push((id, Ok(directory.join(file))));
            }
        }
        if let Some(path) = absolute_env("ORI_MCP_CONFIG") {
            overrides.push(("ori", Ok(path)));
        }
        overrides.push(("minimax-code", minimax_config(&home)));
        overrides.push((
            "deepseek-harness",
            user_path_env(&home, "DSH_HOME").map(|path| {
                path.unwrap_or_else(|| home.join(".dsh"))
                    .join("cordis.patch.yml")
            }),
        ));
        overrides.push(("openclaw", openclaw_config(&home)));
        match user_path_env(&home, "T3CODE_HOME") {
            Ok(Some(dir)) => overrides.push(("t3code", Ok(dir.join("userdata/settings.json")))),
            Err(error) => overrides.push(("t3code", Err(error))),
            Ok(None) => {}
        }
        let hermes_base = if platform == Platform::Windows {
            local.clone().unwrap_or_else(|| home.join("AppData/Local"))
        } else {
            home.clone()
        };
        let suffix = std::env::var("HERMES_DATA_DIR_SUFFIX").unwrap_or_default();
        let hermes_dir = format!(
            "{}{suffix}",
            if platform == Platform::Windows {
                "hermes"
            } else {
                ".hermes"
            }
        );
        let hermes_path = if hermes_dir.contains(['/', '\\']) {
            Err("The Hermes data directory suffix is invalid.".into())
        } else {
            let native = hermes_base.join(hermes_dir);
            let explicit = std::env::var_os("HERMES_HOME")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .map(|path| match path.strip_prefix("~") {
                    Ok(relative) => home.join(relative),
                    Err(_) => path,
                });
            hermes_config(&native, explicit.as_deref())
        };
        overrides.push(("hermes", hermes_path));
        let omp_root = absolute_env("PI_CONFIG_DIR").unwrap_or_else(|| home.join(".omp"));
        let profile = std::env::var("OMP_PROFILE")
            .or_else(|_| std::env::var("PI_PROFILE"))
            .ok()
            .filter(|p| !p.is_empty() && p != "default");
        let omp_agent = if let Some(profile) = profile {
            if Path::new(&profile).components().count() != 1
                || !matches!(
                    Path::new(&profile).components().next(),
                    Some(std::path::Component::Normal(_))
                )
            {
                return Err("The Oh My Pi profile name is invalid.".into());
            }
            omp_root.join("profiles").join(profile).join("agent")
        } else {
            absolute_env("PI_CODING_AGENT_DIR").unwrap_or_else(|| omp_root.join("agent"))
        };
        overrides.push(("omp", Ok(omp_agent.join("mcp.json"))));
        if let Some(agent_dir) = absolute_env("PI_CODING_AGENT_DIR") {
            overrides.push(("pi", Ok(agent_dir.join("mcp.json"))));
        }
        let data = absolute_env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let mise_installs = absolute_env("MISE_DATA_DIR")
            .unwrap_or_else(|| data.join("mise"))
            .join("installs");
        Ok(Self {
            apps: vec![PathBuf::from("/Applications"), home.join("Applications")],
            home,
            config,
            support,
            bins,
            programs,
            windows: platform == Platform::Windows,
            overrides,
            mise_installs,
        })
    }

    pub fn path(&self, assistant: &Assistant) -> PathBuf {
        match assistant.id {
            "claude" => self.support.join(assistant.config),
            "devin" if self.windows => self.support.join(assistant.config),
            "crush" | "devin" | "muse" => self.config.join(assistant.config),
            "kilo" => {
                let json = self.config.join(assistant.config);
                let folder = json.parent().unwrap();
                // Kilo loads multiple global layers; edit the highest existing
                // one so an older definition cannot shadow this change.
                [
                    "opencode.jsonc",
                    "opencode.json",
                    "kilo.jsonc",
                    "kilo.json",
                    "config.json",
                ]
                .iter()
                .map(|name| folder.join(name))
                .find(|path| path.symlink_metadata().is_ok())
                .unwrap_or(json)
            }
            "amp" | "opencode" => {
                let json = self.config.join(assistant.config);
                let jsonc = json.with_extension("jsonc");
                // OpenCode prioritizes JSONC; Amp uses JSONC as a fallback.
                // Never bypass an existing symlink or an invalid native file.
                if jsonc.symlink_metadata().is_ok()
                    && (assistant.id == "opencode" || json.symlink_metadata().is_err())
                {
                    jsonc
                } else {
                    json
                }
            }
            _ => self.home.join(assistant.config),
        }
    }

    pub fn config_path(&self, assistant: &Assistant) -> Result<PathBuf, String> {
        self.overrides
            .iter()
            .find(|(id, _)| *id == assistant.id)
            .map_or_else(|| Ok(self.path(assistant)), |(_, path)| path.clone())
    }

    pub fn detected(&self, assistant: &Assistant, path: &Path) -> bool {
        // ~/.agents/mcp.json is shared, not evidence that Freebuff is installed.
        (assistant.id != "freebuff" && path.exists())
            || match assistant.id {
                "hermes" => path.parent().is_some_and(|home| {
                    let profile_dir = home.parent().filter(|dir| dir.ends_with("profiles"));
                    let root = profile_dir.and_then(Path::parent).unwrap_or(home);
                    root.join("hermes-agent/pyproject.toml").is_file()
                }),
                "antigravity" => self.home.join(".gemini/antigravity").is_dir(),
                "minimax-code" => path
                    .parent()
                    .is_some_and(|directory| directory.join("config.yaml").is_file()),
                "t3code" => path.parent().is_some_and(Path::is_dir),
                _ => false,
            }
            || (matches!(
                assistant.id,
                "claude" | "vscode" | "amp" | "crush" | "devin"
            ) && path.parent().is_some_and(Path::is_dir))
            || (!assistant.marker.is_empty() && self.home.join(assistant.marker).is_dir())
            || self.apps.iter().any(|root| {
                assistant
                    .apps
                    .iter()
                    .any(|app| root.join(format!("{app}.app")).is_dir())
            })
            || self.programs.iter().any(|root| {
                assistant
                    .windows_apps
                    .iter()
                    .any(|app| root.join(app).is_file())
            })
            || assistant.commands.iter().any(|name| {
                // Windows itself ships cmd.exe; the npm package also provides
                // three unambiguous command names on every platform.
                if self.windows && *name == "cmd" {
                    return false;
                }
                self.bins.iter().any(|directory| {
                    if directory == &self.mise_installs.with_file_name("shims") {
                        return false;
                    }
                    let candidate = directory.join(name);
                    is_executable(&candidate, self.windows)
                        || (self.windows
                            && ["exe", "cmd", "bat"]
                                .iter()
                                .any(|ext| is_executable(&candidate.with_extension(ext), true)))
                })
            })
            || self.mise_detected(assistant)
    }

    fn mise_detected(&self, assistant: &Assistant) -> bool {
        // Omarchy ships lazy launchers even for tools not installed yet. Check
        // only known mise tool directories, at most 32 versions each; no launch.
        let alias = match assistant.id {
            "omp" => "oh-my-pi",
            "kiro" => "http-kiro-cli",
            "devin" => "http-devin",
            "antigravity" => "antigravity-cli",
            "command-code" => "npm-command-code",
            "kilo" => "npm-kilocode-cli",
            "kimi" => "npm-moonshot-ai-kimi-code",
            "minimax-code" => "npm-minimax-ai-code",
            "deepseek-harness" => "npm-deepseek-ai-dsh",
            "muse" => "http-muse",
            "freebuff" => "npm-freebuff",
            _ => assistant.id,
        };
        assistant
            .commands
            .iter()
            .copied()
            .chain([alias])
            .any(|tool| {
                let Ok(versions) = std::fs::read_dir(self.mise_installs.join(tool)) else {
                    return false;
                };
                versions.take(32).flatten().any(|version| {
                    assistant.commands.iter().any(|command| {
                        [
                            version.path(),
                            version.path().join("bin"),
                            version.path().join("node_modules/.bin"),
                        ]
                        .iter()
                        .any(|dir| {
                            let candidate = dir.join(command);
                            is_executable(&candidate, self.windows)
                                || (self.windows
                                    && ["exe", "cmd", "bat"].iter().any(|ext| {
                                        is_executable(&candidate.with_extension(ext), true)
                                    }))
                        })
                    })
                })
            })
    }
}

fn simple_profile(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

fn minimax_config(home: &Path) -> Result<PathBuf, String> {
    for name in ["MINIMAX_DATA_DIR", "MAVIS_DATA_DIR"] {
        if let Some(value) = std::env::var_os(name).filter(|value| !value.is_empty()) {
            let path = PathBuf::from(value);
            if !path.is_absolute() {
                return Err(format!(
                    "Use an absolute {name} before setting up MiniMax Code."
                ));
            }
            return Ok(path.join("mcp.json"));
        }
    }
    let profile = std::env::var("MAVIS_PROFILE").unwrap_or_default();
    let directory = match profile.trim() {
        "" | "default" => ".minimax".into(),
        name if simple_profile(name) => format!(".minimax-{name}"),
        _ => return Err("The MiniMax Code profile name is invalid.".into()),
    };
    Ok(home.join(directory).join("mcp.json"))
}

fn openclaw_config(home: &Path) -> Result<PathBuf, String> {
    if let Some(path) = user_path_env(home, "OPENCLAW_CONFIG_PATH")? {
        return Ok(path);
    }
    if let Some(state) = user_path_env(home, "OPENCLAW_STATE_DIR")? {
        return Ok(state.join("openclaw.json"));
    }
    let profile = std::env::var("OPENCLAW_PROFILE").unwrap_or_default();
    let folder = match profile.trim() {
        "" | "default" => ".openclaw".into(),
        name if simple_profile(name) => format!(".openclaw-{name}"),
        _ => return Err("The OpenClaw profile name is invalid.".into()),
    };
    let root = user_path_env(home, "OPENCLAW_HOME")?.unwrap_or_else(|| home.to_path_buf());
    Ok(root.join(folder).join("openclaw.json"))
}

fn user_path_env(home: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let Some(value) = std::env::var_os(name).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let path = PathBuf::from(value);
    let path = match path.strip_prefix("~") {
        Ok(relative) => home.join(relative),
        Err(_) => path,
    };
    if path.is_absolute()
        && !path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        Ok(Some(path))
    } else {
        Err(format!(
            "Use an absolute {name} before setting up this assistant."
        ))
    }
}

fn hermes_config(native: &Path, explicit: Option<&Path>) -> Result<PathBuf, String> {
    let home = explicit.unwrap_or(native);
    if !home.is_absolute()
        || home
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Use an absolute HERMES_HOME before setting up Hermes.".into());
    }
    if home
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "profiles")
    {
        return Ok(home.join("config.yaml"));
    }
    let root = if home.starts_with(native) {
        native
    } else {
        home
    };
    let active = root.join("active_profile");
    let file = match std::fs::symlink_metadata(&active) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(home.join("config.yaml"))
        }
        Ok(meta) if meta.is_file() && meta.len() <= 256 => std::fs::File::open(active).ok(),
        _ => None,
    };
    let mut name = String::new();
    if file
        .and_then(|file| file.take(257).read_to_string(&mut name).ok())
        .is_none()
        || name.len() > 256
    {
        return Err("The active Hermes profile could not be read.".into());
    }
    let name = name
        .trim_start_matches('\u{feff}')
        .trim()
        .to_ascii_lowercase();
    if name.is_empty() || name == "default" {
        return Ok(home.join("config.yaml"));
    }
    let profile = home.join("profiles").join(&name);
    if !simple_profile(&name) || !profile.is_dir() {
        return Err("The active Hermes profile is invalid or missing. Switch profiles in Hermes and scan again.".into());
    }
    Ok(profile.join("config.yaml"))
}

fn absolute_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn is_executable(path: &Path, windows: bool) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    if path
        .symlink_metadata()
        .is_ok_and(|metadata| !metadata.file_type().is_symlink())
    {
        // Read only the bounded launcher prefix; never source or execute it.
        if let Ok(file) = std::fs::File::open(path) {
            let mut prefix = Vec::new();
            if file.take(4096).read_to_end(&mut prefix).is_ok() {
                let prefix = String::from_utf8_lossy(&prefix);
                if prefix.starts_with("#!")
                    && (prefix.contains("mise use ")
                        || prefix.contains("mise x ")
                        || prefix.contains("mise exec "))
                {
                    return false;
                }
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        windows || metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = windows;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_is_bounded_and_does_not_create_files() {
        let root = std::env::temp_dir().join(format!(
            "student-mcp-discovery-{}",
            crate::config::random_hex(8)
        ));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let mut computer = Computer {
            home: root.clone(),
            config: root.join("config"),
            support: root.join("support"),
            bins: vec![root.join("bin")],
            apps: vec![root.join("apps")],
            programs: vec![root.join("programs")],
            windows: true,
            overrides: vec![],
            mise_installs: root.join("mise/installs"),
        };
        for assistant in ASSISTANTS {
            assert!(!computer.detected(assistant, &computer.path(assistant)));
        }
        std::fs::write(root.join("bin/omp.cmd"), "must never be executed").unwrap();
        std::fs::create_dir_all(root.join("apps/Cursor.app")).unwrap();
        std::fs::create_dir_all(root.join("programs/OpenCode")).unwrap();
        std::fs::write(
            root.join("programs/OpenCode/OpenCode.exe"),
            "not executable",
        )
        .unwrap();
        for id in ["omp", "cursor", "opencode"] {
            let a = find(id).unwrap();
            assert!(computer.detected(a, &computer.path(a)));
        }
        computer.windows = false;
        assert!(!computer.detected(
            find("claude-code").unwrap(),
            &computer.path(find("claude-code").unwrap())
        ));
        assert!(!root.join("config").exists());
        assert!(!root.join(".omp").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn test_computer(root: &Path, platform: Platform) -> Computer {
        let home = root.join("home");
        let appdata = root.join("AppData/Roaming");
        let local = root.join("AppData/Local");
        let config = home.join(".config");
        let support = match platform {
            Platform::Macos => home.join("Library/Application Support"),
            Platform::Windows => appdata.clone(),
            Platform::Linux => config.clone(),
        };
        let mut bins = extra_bins(&home, Some(&appdata), Some(&local), platform);
        bins.push(root.join("bin"));
        Computer {
            home,
            config,
            support,
            bins,
            apps: vec![root.join("apps")],
            programs: program_roots(
                Some(&local),
                Some(&root.join("ProgramFiles")),
                Some(&root.join("ProgramFilesX86")),
            ),
            windows: platform == Platform::Windows,
            overrides: vec![],
            mise_installs: root.join("mise/installs"),
        }
    }

    fn create_test_file(path: &Path, executable: bool) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "not executed").unwrap();
        #[cfg(unix)]
        if executable {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let _ = executable;
    }

    #[test]
    fn every_assistant_is_detectable_on_linux_macos_and_windows() {
        for platform in [Platform::Linux, Platform::Macos, Platform::Windows] {
            let root = std::env::temp_dir().join(format!(
                "student-mcp-matrix-{}-{}",
                crate::config::random_hex(8),
                matches!(platform, Platform::Windows)
            ));
            let computer = test_computer(&root, platform);
            for assistant in ASSISTANTS {
                let command = assistant.commands[0];
                let executable = if platform == Platform::Windows {
                    root.join("bin").join(format!("{command}.cmd"))
                } else {
                    root.join("bin").join(command)
                };
                create_test_file(&executable, true);
                assert!(
                    computer.detected(assistant, &computer.path(assistant)),
                    "{} was not detected from its command on {:?}",
                    assistant.id,
                    platform
                );
                std::fs::remove_file(executable).unwrap();
            }
            for assistant in ASSISTANTS {
                if assistant.id == "freebuff" {
                    continue;
                }
                let path = computer.path(assistant);
                create_test_file(&path, false);
                assert!(
                    computer.detected(assistant, &path),
                    "{} was not detected from its config on {:?}",
                    assistant.id,
                    platform
                );
                std::fs::remove_file(path).unwrap();
            }
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn every_bundled_app_is_detected_on_macos_and_windows() {
        let root =
            std::env::temp_dir().join(format!("student-mcp-apps-{}", crate::config::random_hex(8)));
        let mac = test_computer(&root, Platform::Macos);
        for assistant in ASSISTANTS.iter().filter(|item| !item.apps.is_empty()) {
            let bundle = mac.apps[0].join(format!("{}.app", assistant.apps[0]));
            std::fs::create_dir_all(&bundle).unwrap();
            assert!(
                mac.detected(assistant, &mac.path(assistant)),
                "{}",
                assistant.id
            );
            std::fs::remove_dir_all(bundle).unwrap();
        }
        let windows = test_computer(&root, Platform::Windows);
        for assistant in ASSISTANTS
            .iter()
            .filter(|item| !item.windows_apps.is_empty())
        {
            let executable = windows.programs[0].join(assistant.windows_apps[0]);
            create_test_file(&executable, false);
            assert!(
                windows.detected(assistant, &windows.path(assistant)),
                "{}",
                assistant.id
            );
            std::fs::remove_file(executable).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn common_cli_install_folders_are_checked_per_platform() {
        let root =
            std::env::temp_dir().join(format!("student-mcp-bins-{}", crate::config::random_hex(8)));
        let home = root.join("home");
        let appdata = root.join("Roaming");
        let local = root.join("Local");
        let linux = extra_bins(&home, Some(&appdata), Some(&local), Platform::Linux);
        assert!(linux.contains(&home.join(".minimax-code/bin")));
        assert!(linux.contains(&home.join(".openclaw/bin")));
        assert!(linux.contains(&home.join(".ori/bin")));
        assert!(linux.contains(&PathBuf::from("/snap/bin")));
        let macos = extra_bins(&home, Some(&appdata), Some(&local), Platform::Macos);
        assert!(macos.contains(&PathBuf::from("/opt/homebrew/bin")));
        assert!(macos.contains(&PathBuf::from("/usr/local/bin")));
        let windows = extra_bins(&home, Some(&appdata), Some(&local), Platform::Windows);
        for expected in [
            appdata.join("npm"),
            local.join("pnpm"),
            local.join("Microsoft/WinGet/Links"),
            local.join("Microsoft/WindowsApps"),
            local.join("hermes/bin"),
            local.join("agy/bin"),
            home.join("scoop/shims"),
        ] {
            assert!(windows.contains(&expected), "{}", expected.display());
        }
        let programs = program_roots(Some(&local), Some(&root.join("PF")), None);
        std::fs::create_dir_all(&root).unwrap();
        assert!(programs.contains(&local.join("Programs")));
        assert!(programs.contains(&local.join("Microsoft/WindowsApps")));
        assert!(programs.contains(&root.join("PF")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rescan_detects_opencode_desktop_installed_in_windows_default_folder() {
        let root = std::env::temp_dir().join(format!(
            "student-mcp-rescan-{}",
            crate::config::random_hex(8)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let programs = root.join("programs");
        let computer = Computer {
            home: root.clone(),
            config: root.join("config"),
            support: root.join("support"),
            bins: vec![],
            apps: vec![],
            programs: vec![programs.clone()],
            windows: true,
            overrides: vec![],
            mise_installs: root.join("mise/installs"),
        };
        let opencode = find("opencode").unwrap();
        let config = computer.path(opencode);
        assert!(!computer.detected(opencode, &config));
        let executable = programs.join("opencode-desktop/opencode.exe");
        std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
        std::fs::write(&executable, "not executed").unwrap();
        assert!(computer.detected(opencode, &config));
        assert!(!config.exists(), "Scanning must remain read-only");
        std::fs::remove_file(&executable).unwrap();
        let renamed = programs.join("opencode-desktop/opencode-desktop.exe");
        std::fs::write(&renamed, "not executed").unwrap();
        assert!(computer.detected(opencode, &config));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn jsonc_has_precedence_and_claude_code_is_not_desktop() {
        let root = std::env::temp_dir().join(format!(
            "student-mcp-paths-{}",
            crate::config::random_hex(8)
        ));
        std::fs::create_dir_all(root.join("opencode")).unwrap();
        let computer = Computer {
            home: root.clone(),
            config: root.clone(),
            support: root.join("support"),
            bins: vec![],
            apps: vec![],
            programs: vec![],
            windows: false,
            overrides: vec![],
            mise_installs: root.join("mise/installs"),
        };
        std::fs::write(root.join(".claude.json"), "{}").unwrap();
        assert!(computer.detected(
            find("claude-code").unwrap(),
            &computer.path(find("claude-code").unwrap())
        ));
        assert!(!computer.detected(
            find("claude").unwrap(),
            &computer.path(find("claude").unwrap())
        ));
        std::fs::write(root.join("opencode/opencode.jsonc"), "{}").unwrap();
        assert_eq!(
            computer.path(find("opencode").unwrap()),
            root.join("opencode/opencode.jsonc")
        );
        std::fs::create_dir_all(root.join("amp")).unwrap();
        std::fs::write(root.join("amp/settings.jsonc"), "{}").unwrap();
        assert_eq!(
            computer.path(find("amp").unwrap()),
            root.join("amp/settings.jsonc")
        );
        std::fs::write(root.join("amp/settings.json"), "{}").unwrap();
        assert_eq!(
            computer.path(find("amp").unwrap()),
            root.join("amp/settings.json")
        );
        for (id, relative) in [
            ("pi", ".pi/agent/mcp.json"),
            ("qwen", ".qwen/settings.json"),
            ("kiro", ".kiro/settings/mcp.json"),
            ("crush", "crush/crush.json"),
            ("devin", "devin/mcp_config.json"),
            ("hermes", ".hermes/config.yaml"),
            ("antigravity", ".gemini/config/mcp_config.json"),
            ("command-code", ".commandcode/mcp.json"),
            ("kilo", "kilo/kilo.json"),
            ("kimi", ".kimi-code/mcp.json"),
            ("openclaw", ".openclaw/openclaw.json"),
            ("ori", ".ori/mcp.json"),
            ("minimax-code", ".minimax/mcp.json"),
            ("deepseek-harness", ".dsh/cordis.patch.yml"),
            ("muse", "muse/settings.json"),
            ("freebuff", ".agents/mcp.json"),
        ] {
            assert_eq!(
                computer.path(find(id).unwrap()),
                root.join(relative),
                "{id}"
            );
        }
        std::fs::create_dir_all(root.join(".agents")).unwrap();
        let freebuff = find("freebuff").unwrap();
        std::fs::write(computer.path(freebuff), "{}").unwrap();
        assert!(!computer.detected(freebuff, &computer.path(freebuff)));
        std::fs::create_dir_all(root.join("kilo")).unwrap();
        for (name, expected) in [
            ("config.json", "config.json"),
            ("kilo.jsonc", "kilo.jsonc"),
            ("kilo.json", "kilo.jsonc"),
            ("opencode.json", "opencode.json"),
        ] {
            std::fs::write(root.join("kilo").join(name), "{}").unwrap();
            assert_eq!(
                computer.path(find("kilo").unwrap()),
                root.join("kilo").join(expected)
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hermes_targets_the_active_or_explicit_profile_without_a_fallback_write() {
        let root = std::env::temp_dir().join(format!(
            "student-mcp-hermes-profiles-{}",
            crate::config::random_hex(8)
        ));
        let default_home = root.join(".hermes");
        let work = default_home.join("profiles/work");
        let study = default_home.join("profiles/study");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&study).unwrap();
        assert_eq!(
            hermes_config(&default_home, None).unwrap(),
            default_home.join("config.yaml")
        );
        std::fs::write(default_home.join("active_profile"), "\u{feff}Study\n").unwrap();
        assert_eq!(
            hermes_config(&default_home, None).unwrap(),
            study.join("config.yaml")
        );
        assert_eq!(
            hermes_config(&default_home, Some(&work)).unwrap(),
            work.join("config.yaml")
        );
        std::fs::write(default_home.join("active_profile"), "../../outside\n").unwrap();
        assert!(hermes_config(&default_home, None).is_err());
        std::fs::write(default_home.join("active_profile"), "missing\n").unwrap();
        assert!(hermes_config(&default_home, None).is_err());
        assert!(!default_home.join("config.yaml").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn omarchy_lazy_launchers_are_not_installations_and_mise_is_read_only() {
        use std::os::unix::fs::PermissionsExt;
        let root =
            std::env::temp_dir().join(format!("student-mcp-mise-{}", crate::config::random_hex(8)));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let mut computer = Computer {
            home: root.clone(),
            config: root.join("config"),
            support: root.join("support"),
            bins: vec![root.join("bin")],
            apps: vec![],
            programs: vec![],
            windows: false,
            overrides: vec![],
            mise_installs: root.join("mise/installs"),
        };
        let launcher = root.join("bin/pi");
        let source = "#!/bin/sh\nmise use -g pi\nmise x -- pi \"$@\"\n";
        std::fs::write(&launcher, source).unwrap();
        std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o700)).unwrap();
        let pi = find("pi").unwrap();
        let shims = root.join("mise/shims");
        std::fs::create_dir_all(&shims).unwrap();
        std::os::unix::fs::symlink("/bin/sh", shims.join("pi")).unwrap();
        computer.bins.push(shims);
        assert!(
            !computer.detected(pi, &computer.path(pi)),
            "The lazy wrapper must not trigger installation or count as installed"
        );
        let installed = computer.mise_installs.join("pi/1.3.0/bin/pi");
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, "#!/bin/sh\nexit 77\n").unwrap();
        std::fs::set_permissions(&installed, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(computer.detected(pi, &computer.path(pi)));
        let kilo = find("kilo").unwrap();
        let npm_bin = computer
            .mise_installs
            .join("npm-kilocode-cli/1.0.0/node_modules/.bin/kilo");
        std::fs::create_dir_all(npm_bin.parent().unwrap()).unwrap();
        std::fs::write(&npm_bin, "#!/bin/sh\nexit 77\n").unwrap();
        std::fs::set_permissions(&npm_bin, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(computer.detected(kilo, &computer.path(kilo)));
        assert_eq!(std::fs::read_to_string(launcher).unwrap(), source);
        assert!(!root.join(".pi").exists() && !root.join("config").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
