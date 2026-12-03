use crate::types::{ActivityKind, ToolClassification};

pub fn classify_tool(tool_name: Option<&str>) -> ToolClassification {
    let Some(raw) = tool_name else {
        return ToolClassification {
            kind: ActivityKind::Tool,
            label: "Executing tool".to_string(),
            emoji: "🛠️".to_string(),
        };
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ToolClassification {
            kind: ActivityKind::Tool,
            label: "Executing tool".to_string(),
            emoji: "🛠️".to_string(),
        };
    }

    let normalized = trimmed.to_lowercase();
    let mapped = match normalized.as_str() {
        "terminal" => Some((ActivityKind::Terminal, "Running terminal command", "💻")),
        "process_manage" => Some((ActivityKind::Terminal, "Managing background process", "⚙️")),
        "execute_code" => Some((ActivityKind::Terminal, "Executing Python code", "🐍")),

        "read_file" => Some((ActivityKind::Reading, "Reading files", "📖")),
        "search_files" => Some((ActivityKind::Reading, "Searching codebase", "🔎")),
        "skill_view" => Some((ActivityKind::Reading, "Reading skill", "📘")),
        "skills_list" => Some((ActivityKind::Reading, "Listing skills", "📚")),
        "session_search" => Some((ActivityKind::Reading, "Searching past sessions", "🗂️")),

        "write_file" => Some((ActivityKind::Writing, "Writing file", "✍️")),
        "patch" => Some((ActivityKind::Writing, "Editing file", "🩹")),
        "skill_manage" => Some((ActivityKind::Writing, "Updating skill", "📝")),
        "memory" => Some((ActivityKind::Writing, "Updating memory", "🧠")),

        "browser_exec" => Some((ActivityKind::Browser, "Using browser automation", "🌐")),
        "web_search" => Some((ActivityKind::Browser, "Searching the web", "🔍")),
        "web_extract" => Some((ActivityKind::Browser, "Reading web page", "📄")),

        "delegate_task" => Some((ActivityKind::Tool, "Running subagent task", "🤖")),
        "vision_analyze" => Some((ActivityKind::Tool, "Analyzing image", "👁️")),
        "text_to_speech" => Some((ActivityKind::Tool, "Generating speech", "🔊")),
        "clarify" => Some((ActivityKind::Tool, "Asking user", "💬")),
        _ => None,
    };

    if let Some((kind, label, emoji)) = mapped {
        return ToolClassification {
            kind,
            label: label.to_string(),
            emoji: emoji.to_string(),
        };
    }

    if normalized.starts_with("mcp__") {
        let server = normalized.split("__").nth(1).unwrap_or("mcp");
        return ToolClassification {
            kind: ActivityKind::Tool,
            label: format!("Using MCP ({server})"),
            emoji: "🔌".to_string(),
        };
    }
    if normalized.contains("browser") || normalized.contains("web") {
        return ToolClassification {
            kind: ActivityKind::Browser,
            label: "Using browser tool".to_string(),
            emoji: "🌐".to_string(),
        };
    }
    if normalized.contains("read") || normalized.contains("search") || normalized.contains("list") {
        return ToolClassification {
            kind: ActivityKind::Reading,
            label: "Reading data".to_string(),
            emoji: "📖".to_string(),
        };
    }
    if normalized.contains("write") || normalized.contains("edit") || normalized.contains("patch") {
        return ToolClassification {
            kind: ActivityKind::Writing,
            label: "Editing data".to_string(),
            emoji: "✍️".to_string(),
        };
    }
    if normalized.contains("terminal") || normalized.contains("exec") || normalized.contains("shell")
    {
        return ToolClassification {
            kind: ActivityKind::Terminal,
            label: "Running command".to_string(),
            emoji: "💻".to_string(),
        };
    }

    ToolClassification {
        kind: ActivityKind::Tool,
        label: format!("Running {raw}"),
        emoji: "🛠️".to_string(),
    }
}
