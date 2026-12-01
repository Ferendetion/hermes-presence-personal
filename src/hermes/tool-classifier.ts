import type { ToolClassification } from '../types.js';

const TOOL_MAP: Record<string, ToolClassification> = {
  terminal: { kind: 'terminal', label: 'Running terminal command', emoji: '💻' },
  process_manage: { kind: 'terminal', label: 'Managing background process', emoji: '⚙️' },
  execute_code: { kind: 'terminal', label: 'Executing Python code', emoji: '🐍' },

  read_file: { kind: 'reading', label: 'Reading files', emoji: '📖' },
  search_files: { kind: 'reading', label: 'Searching codebase', emoji: '🔎' },
  skill_view: { kind: 'reading', label: 'Reading skill', emoji: '📘' },
  skills_list: { kind: 'reading', label: 'Listing skills', emoji: '📚' },
  session_search: { kind: 'reading', label: 'Searching past sessions', emoji: '🗂️' },

  write_file: { kind: 'writing', label: 'Writing file', emoji: '✍️' },
  patch: { kind: 'writing', label: 'Editing file', emoji: '🩹' },
  skill_manage: { kind: 'writing', label: 'Updating skill', emoji: '📝' },
  memory: { kind: 'writing', label: 'Updating memory', emoji: '🧠' },

  browser_exec: { kind: 'browser', label: 'Using browser automation', emoji: '🌐' },
  web_search: { kind: 'browser', label: 'Searching the web', emoji: '🔍' },
  web_extract: { kind: 'browser', label: 'Reading web page', emoji: '📄' },

  delegate_task: { kind: 'tool', label: 'Running subagent task', emoji: '🤖' },
  vision_analyze: { kind: 'tool', label: 'Analyzing image', emoji: '👁️' },
  text_to_speech: { kind: 'tool', label: 'Generating speech', emoji: '🔊' },
  clarify: { kind: 'tool', label: 'Asking user', emoji: '💬' },
};

export function classifyTool(toolName: string | null | undefined): ToolClassification {
  if (!toolName || toolName.trim() === '') {
    return { kind: 'tool', label: 'Executing tool', emoji: '🛠️' };
  }
  const normalized = toolName.trim().toLowerCase();
  if (TOOL_MAP[normalized]) {
    return TOOL_MAP[normalized];
  }
  if (normalized.startsWith('mcp__')) {
    const parts = normalized.split('__');
    const server = parts[1] ?? 'mcp';
    return { kind: 'tool', label: `Using MCP (${server})`, emoji: '🔌' };
  }
  if (normalized.includes('browser') || normalized.includes('web')) {
    return { kind: 'browser', label: 'Using browser tool', emoji: '🌐' };
  }
  if (normalized.includes('read') || normalized.includes('search') || normalized.includes('list')) {
    return { kind: 'reading', label: 'Reading data', emoji: '📖' };
  }
  if (normalized.includes('write') || normalized.includes('edit') || normalized.includes('patch')) {
    return { kind: 'writing', label: 'Editing data', emoji: '✍️' };
  }
  if (normalized.includes('terminal') || normalized.includes('exec') || normalized.includes('shell')) {
    return { kind: 'terminal', label: 'Running command', emoji: '💻' };
  }
  return { kind: 'tool', label: `Running ${toolName}`, emoji: '🛠️' };
}
