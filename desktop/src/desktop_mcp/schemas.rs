use serde_json::{json, Value};

struct DesktopToolSpec {
    name: &'static str,
    description: &'static str,
    parameters: fn() -> Value,
}

fn render_ui_block_schema() -> Value {
    let action_schema = json!({
        "type": "object",
        "properties": {
            "do": { "type": "string", "enum": ["ask", "open", "copy"] },
            "value": { "type": "string" }
        },
        "required": ["do", "value"]
    });
    json!({
        "type": "object",
        "properties": {
            "kind": {
                "type": "string",
                "enum": ["html", "note", "list", "bars", "graph", "flow", "table", "timeline", "quiz", "math", "button"]
            },
            "html": { "type": "string" },
            "height": { "type": "number" },
            "text": { "type": "string" },
            "tone": { "type": "string" },
            "ordered": { "type": "boolean" },
            "checkable": { "type": "boolean" },
            "items": { "type": "array", "items": { "type": "string" } },
            "unit": { "type": "string" },
            "bars": { "type": "array", "items": { "type": "object" } },
            "plots": { "type": "array", "items": { "type": "object" } },
            "dots": { "type": "array", "items": { "type": "object" } },
            "xLabel": { "type": "string" },
            "yLabel": { "type": "string" },
            "nodes": { "type": "array", "items": { "type": "object" } },
            "links": { "type": "array", "items": { "type": "object" } },
            "columns": { "type": "array", "items": { "type": "string" } },
            "rows": { "type": "array", "items": { "type": "array", "items": { "type": "string" } } },
            "events": { "type": "array", "items": { "type": "object" } },
            "questions": { "type": "array", "items": { "type": "object" } },
            "steps": { "type": "array", "items": { "type": "object" } },
            "label": { "type": "string" },
            "action": action_schema
        },
        "required": ["kind"]
    })
}

fn tool_specs() -> Vec<DesktopToolSpec> {
    vec![
        DesktopToolSpec {
            name: "avi_list_displays",
            description: "List all active desktop displays with screen bounds and scale factors.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {}
                })
            },
        },
        DesktopToolSpec {
            name: "avi_list_windows",
            description: "List currently visible open desktop windows with ownerName, title, x, y, width, height coordinates.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {}
                })
            },
        },
        DesktopToolSpec {
            name: "avi_move_buddy",
            description: "Move the floating Avi companion orb to (x, y) with an optional status label, or return to the user's cursor.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "label": { "type": "string" },
                        "durationMs": { "type": "integer" },
                        "returnToCursor": { "type": "boolean" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_move_cursor",
            description: "Smoothly glide the user's real desktop mouse cursor alongside the Avi buddy to logical screen coordinates (x, y) or relative offset (dx, dy).",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "dx": { "type": "number" },
                        "dy": { "type": "number" },
                        "label": { "type": "string" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_click_at",
            description: "Move the desktop cursor smoothly to (x, y) and perform a left or right mouse click.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "button": { "type": "string", "enum": ["left", "right"] },
                        "clicks": { "type": "integer", "minimum": 1, "maximum": 3 },
                        "label": { "type": "string" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_scroll",
            description: "Scroll vertically on screen (positive deltaY scrolls up, negative scrolls down), optionally moving to (x, y) first.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "deltaY": { "type": "integer" },
                        "x": { "type": "number" },
                        "y": { "type": "number" }
                    },
                    "required": ["deltaY"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_type_text",
            description: "Smoothly type text into the currently focused desktop input field, optionally moving to and clicking (x, y) first, clearing existing input (clearFirst), and pressing Return to submit (pressEnter or submit).",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "text": { "type": "string" },
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "smooth": { "type": "boolean" },
                        "clearFirst": { "type": "boolean" },
                        "pressEnter": { "type": "boolean" },
                        "submit": { "type": "boolean" }
                    },
                    "required": ["text"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_draw_sketch",
            description: "Draw a clean contained floating window card on screen holding a chart, graph, diagram, or sketch. All shape coordinates are local offsets inside the drawing canvas (0, 0 = top-left of drawing area). Includes a clean OS-themed window background by default.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "width": { "type": "number" },
                        "height": { "type": "number" },
                        "background": { "type": "boolean" },
                        "durationMs": { "type": "integer" },
                        "accentColor": { "type": "string" },
                        "shapes": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "kind": {
                                        "type": "string",
                                        "enum": ["freehand_path", "arrow_pointer", "highlight_rect", "spotlight_ring", "callout_label"]
                                    },
                                    "x": { "type": "number" },
                                    "y": { "type": "number" },
                                    "width": { "type": "number" },
                                    "height": { "type": "number" },
                                    "toX": { "type": "number" },
                                    "toY": { "type": "number" },
                                    "points": {
                                        "type": "array",
                                        "items": {
                                            "type": "object",
                                            "properties": {
                                                "x": { "type": "number" },
                                                "y": { "type": "number" }
                                            },
                                            "required": ["x", "y"]
                                        }
                                    },
                                    "label": { "type": "string" },
                                    "color": { "type": "string" }
                                },
                                "required": ["kind"]
                            }
                        }
                    },
                    "required": ["shapes"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_draw_on_screen",
            description: "Draw an interactive visual annotation dynamically on screen (card_panel, highlight_rect, arrow_pointer, spotlight_ring, callout_label, or freehand_path). Set background: true to place a clean floating window card behind the annotation.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "kind": {
                            "type": "string",
                            "enum": ["card_panel", "highlight_rect", "arrow_pointer", "spotlight_ring", "callout_label", "freehand_path"]
                        },
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "width": { "type": "number" },
                        "height": { "type": "number" },
                        "toX": { "type": "number" },
                        "toY": { "type": "number" },
                        "points": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "x": { "type": "number" },
                                    "y": { "type": "number" }
                                },
                                "required": ["x", "y"]
                            }
                        },
                        "label": { "type": "string" },
                        "color": { "type": "string" },
                        "background": { "type": "boolean" },
                        "durationMs": { "type": "integer" }
                    },
                    "required": ["kind", "x", "y"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_annotate_window",
            description: "Locate an open window matching ownerQuery and draw a highlight box and label around it.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "ownerQuery": { "type": "string" },
                        "label": { "type": "string" },
                        "color": { "type": "string" }
                    },
                    "required": ["ownerQuery"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_render_ui",
            description: "Render a dynamic interactive native OS card on screen following avi.'s uniform design system. Pass `html` (self-contained HTML + <style> + <script>) for custom interactive layouts, Kanban boards, timers, dashboards, or widgets, OR `blocks` (note, list, bars, graph, flow, table, timeline, quiz, math, button, html) for structured views. Always follow avi.'s visual standard: use CSS tokens var(--avi-text), var(--avi-text-secondary), var(--avi-text-muted), var(--avi-surface), var(--avi-surface-elevated), var(--avi-border), var(--avi-accent), var(--avi-accent-soft) and base classes (.avi-panel, .avi-item, .avi-badge); keep inner card radii 8px, borders 1px solid var(--avi-border), font 12-13px, zero hardcoded dark/light hex backgrounds, zero decorative emojis or ASCII dividers, and window.avi.ask/copy/open for actions.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "subtitle": { "type": "string" },
                        "tone": { "type": "string", "enum": ["accent", "success", "warning", "danger", "neutral"] },
                        "size": { "type": "string", "enum": ["compact", "normal", "wide"] },
                        "pinned": { "type": "boolean" },
                        "x": { "type": "number" },
                        "y": { "type": "number" },
                        "durationMs": { "type": "integer" },
                        "html": { "type": "string" },
                        "height": { "type": "number" },
                        "blocks": {
                            "type": "array",
                            "items": render_ui_block_schema()
                        }
                    },
                    "required": ["title"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_open_url",
            description: "Open an https:// or http:// URL directly in the user's real default browser (or specified browser app). NEVER try to launch headless Chrome, Playwright, or any external browser_subagent. If focusExisting is true (default), switches cleanly to an already-open tab matching the URL before opening a new one, and returns activeTabs. For web searches, open https://www.google.com/search?q=... or navigate and use avi_inspect_screen + avi_click_at + avi_type_text.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string" },
                        "app": { "type": "string" },
                        "focusExisting": { "type": "boolean" }
                    },
                    "required": ["url"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_list_browser_tabs",
            description: "List currently open tabs (title, URL, app, active state) across the user's running desktop browsers.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {}
                })
            },
        },
        DesktopToolSpec {
            name: "avi_focus_app",
            description: "Smoothly bring an open desktop application window to the foreground (e.g. Chrome, Safari, Arc, VS Code, Terminal, Finder) and glide Avi to it.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "appQuery": { "type": "string" }
                    },
                    "required": ["appQuery"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_switch_tab",
            description: "Cleanly switch tabs in the foreground app or browser. Provide `query` (e.g. 'gmail', 'github') to jump directly to a matching open browser tab by title/URL, `index` (1-9), or `direction` ('next' or 'prev').",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string" },
                        "direction": { "type": "string", "enum": ["next", "prev"] },
                        "index": { "type": "integer", "minimum": 1, "maximum": 9 },
                        "appQuery": { "type": "string" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_press_key",
            description: "Press a single key or OS shortcut (modifiers: ['primary'|'cmd'|'ctrl'|'alt'|'shift'], key: 'enter'|'tab'|'escape'|'l'|'t'|'w'|'r'|'f'|'up'|'down' etc.). 'primary' maps automatically to Command on macOS and Control on Windows/Linux.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "key": { "type": "string" },
                        "modifiers": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    },
                    "required": ["key"]
                })
            },
        },
        DesktopToolSpec {
            name: "avi_inspect_screen",
            description: "Read what is currently visible on screen or inside a specific window: returns open browser tab URLs/titles plus OCR-extracted visible text lines with exact (x, y, width, height) screen click coordinates. Pass includeImage: true to also attach a PNG screenshot.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "windowQuery": { "type": "string" },
                        "includeImage": { "type": "boolean" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_get_settings",
            description: "Inspect Avi's current non-secret app preferences (theme, accentColor, glassOpacity, activeProviderId, activeModelId, cursorCompanion, voice, shortcuts, showDockIcon, launchAtLogin) plus available non-secret providers and native OS voices.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {}
                })
            },
        },
        DesktopToolSpec {
            name: "avi_update_settings",
            description: "Dynamically update Avi's own non-secret preferences live (theme: 'system'|'light'|'dark', accentColor: '#RRGGBB', glassOpacity, activeProviderId, activeModelId, activeProjectDir, showDockIcon, launchAtLogin, cursorCompanion, voice, shortcuts). Never reads or modifies API keys, credentials, secrets, privacy permissions, or execution mode.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {
                        "theme": { "type": "string", "enum": ["system", "light", "dark"] },
                        "accentColor": { "type": "string" },
                        "glassOpacity": { "type": "number" },
                        "activeProviderId": { "type": "string" },
                        "activeModelId": { "type": "string" },
                        "activeProjectDir": { "type": "string" },
                        "showDockIcon": { "type": "boolean" },
                        "launchAtLogin": { "type": "boolean" },
                        "cursorCompanion": { "type": "object" },
                        "voice": { "type": "object" },
                        "shortcuts": { "type": "object" }
                    }
                })
            },
        },
        DesktopToolSpec {
            name: "avi_clear_screen",
            description: "Clear all drawn screen annotations and return the Avi buddy orb to the user's cursor.",
            parameters: || {
                json!({
                    "type": "object",
                    "properties": {}
                })
            },
        },
    ]
}

pub fn mcp_tools_json() -> Vec<Value> {
    tool_specs()
        .into_iter()
        .map(|s| {
            json!({
                "name": s.name,
                "description": s.description,
                "inputSchema": (s.parameters)()
            })
        })
        .collect()
}

pub fn openai_tools_json() -> Vec<Value> {
    tool_specs()
        .into_iter()
        .map(|s| {
            json!({
                "type": "function",
                "function": {
                    "name": s.name,
                    "description": s.description,
                    "parameters": (s.parameters)()
                }
            })
        })
        .collect()
}

pub fn gemini_tools_json() -> Vec<Value> {
    tool_specs()
        .into_iter()
        .map(|s| {
            json!({
                "name": s.name,
                "description": s.description,
                "parameters": (s.parameters)()
            })
        })
        .collect()
}

pub fn claude_tools_json() -> Vec<Value> {
    tool_specs()
        .into_iter()
        .map(|s| {
            json!({
                "name": s.name,
                "description": s.description,
                "input_schema": (s.parameters)()
            })
        })
        .collect()
}

pub fn companion_tools_hint() -> &'static str {
    "- Desktop, browser & app settings tools enabled: avi_open_url, avi_list_browser_tabs, avi_focus_app, avi_switch_tab, avi_press_key, avi_inspect_screen, avi_get_settings, avi_update_settings, avi_list_displays, avi_list_windows, avi_move_buddy, avi_move_cursor, avi_click_at, avi_scroll, avi_type_text, avi_render_ui, avi_draw_sketch, avi_draw_on_screen, avi_annotate_window, avi_clear_screen.
- Self-configuration workflow: when the user asks to change Avi's own appearance or settings (e.g. theme light/dark/system, purple/green/custom hex accent color, cursor orb behavior/trail/scale, voice/spoken replies, shortcuts, active model), call avi_get_settings or avi_update_settings directly so changes take effect live (API keys, secrets, privacy permissions, and execution mode are redacted/protected and user-only).
- Browser & web workflow: NEVER invoke an external browser_subagent, DevTools Chrome, or tell the user to run /browser or enable remote debugging. Always use avi-desktop directly on the user's live desktop browser: call avi_open_url(url) (or avi_list_browser_tabs / avi_switch_tab(query)), then avi_inspect_screen(windowQuery) to read open tabs and visible page elements with exact coordinates, avi_click_at(x, y) to click inputs/buttons, avi_type_text(text, smooth: true, pressEnter: true) to type smoothly and submit, and avi_press_key(key, modifiers) for real keyboard shortcuts (Return, Tab, Escape, primary+l).
- Visual UI workflow: prefer avi_render_ui to build interactive desktop cards using avi.'s single uniform UI standard: for Kanban boards, trackers, dashboards, calendars, or bespoke widgets pass self-contained `html` using var(--avi-*) theme tokens and .avi-panel/.avi-item/.avi-badge classes (8px radius, 1px var(--avi-border), zero hardcoded theme colors or emojis, with window.avi.ask/copy/open); for quick charts or lists pass structured `blocks`."
}

pub fn is_desktop_tool_name(name: &str) -> bool {
    name.starts_with("avi_")
}
