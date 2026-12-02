// Loaded inside the sandbox. Only public workspace metadata is passed here.
import { relative, sep } from "node:path";
import { CustomEditor } from "@earendil-works/pi-coding-agent";
import { CURSOR_MARKER, Text, renderFakeCursor, stripTerminalSequences, truncateToWidth, visibleWidth } from "@earendil-works/pi-tui";

// BEGIN GENERATED BRAND ART
const LOGOS = [
  {
    "width": 52,
    "lines": [
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣰⣾⣿⣿⣦⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢠⣿⣿⣿⣿⣿⡆⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣾⣿⣿⣿⣿⣿⣧⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣸⣿⣿⣿⣿⣿⣿⣿⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⢠⣿⣿⣿⣿⣿⣿⣿⣿⡆⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⠀⣼⣿⣿⣿⣿⣿⣿⣿⣿⣇⠀⠀⠀⠀⠀⠀⠀⢀⣾⣿⣿⣿⣧⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⢰⣿⣿⣿⣿⡿⣿⣿⣿⣿⣿⠀⠀⠀⠀⠀⠀⢠⣿⣿⣿⣿⣿⣿⡆⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⠀⣾⣿⣿⣿⣿⠇⣿⣿⣿⣿⣿⡆⠀⠀⠀⠀⢠⣿⣿⣿⣿⣿⣿⣿⣧⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⢸⣿⣿⣿⣿⡟⠀⢸⣿⣿⣿⣿⣧⠀⠀⠀⢀⣿⣿⣿⣿⣿⣿⣿⣿⣿⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⠀⣿⣿⣿⣿⣿⠃⠀⠈⣿⣿⣿⣿⣿⡀⠀⠀⣾⣿⣿⣿⣿⢿⣿⣿⣿⣿⡇⠀⠀⠀⠀⠀⢀⣴⣶⣷⣦⡄⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⣸⣿⣿⣿⣿⡏⠀⠀⠀⢻⣿⣿⣿⣿⣇⠀⣼⣿⣿⣿⣿⡟⠘⣿⣿⣿⣿⣿⠀⠀⠀⠀⢀⣾⣿⣿⣿⣿⣷⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⢀⣿⣿⣿⣿⣿⠁⠀⠀⠀⠘⣿⣿⣿⣿⣿⣴⣿⣿⣿⣿⡿⠀⠀⢻⣿⣿⣿⣿⡇⠀⠀⢠⣿⣿⣿⣿⣿⣿⣿⣇⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⣼⣿⣿⣿⣿⡏⠀⠀⠀⠀⠀⢹⣿⣿⣿⣿⣿⣿⣿⣿⣿⠃⠀⠀⠘⣿⣿⣿⣿⣿⠀⢀⣾⣿⣿⣿⣿⣿⣿⣿⣿⡄⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⢠⣿⣿⣿⣿⡿⠀⠀⠀⠀⠀⠀⠀⢿⣿⣿⣿⣿⣿⣿⣿⠃⠀⠀⠀⠀⢻⣿⣿⣿⣿⣇⣾⣿⣿⣿⣿⡟⣿⣿⣿⣿⣷⡀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⣾⣿⣿⣿⣿⠇⠀⠀⠀⠀⠀⠀⠀⠈⢿⣿⣿⣿⣿⣿⠏⠀⠀⠀⠀⠀⠈⣿⣿⣿⣿⣿⣿⣿⣿⣿⡟⠀⢹⣿⣿⣿⣿⣧⠀⠀⠀⠀",
      "⠀⠀⠀⣸⣿⣿⣿⣿⡟⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠻⢿⣿⠿⠃⠀⠀⠀⠀⠀⠀⠀⠸⣿⣿⣿⣿⣿⣿⣿⡿⠀⠀⠀⢿⣿⣿⣿⣿⣆⠀⠀⠀",
      "⠀⠀⢠⣿⣿⣿⣿⣿⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢻⣿⣿⣿⣿⣿⡿⠁⠀⠀⠀⠘⣿⣿⣿⣿⣿⡄⠀⠀",
      "⠀⠀⣾⣿⣿⣿⣿⠇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠻⣿⣿⣿⠟⠁⠀⠀⠀⠀⠀⠸⣿⣿⣿⣿⣿⡄⠀",
      "⠀⣸⣿⣿⣿⣿⡟⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠹⣿⣿⣿⣿⣿⡄",
      "⠠⣿⣿⣿⣿⡿⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠹⣿⣿⣿⣿⡇",
      "⠀⠙⠿⠿⠟⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠛⠛⠋⠀"
    ]
  },
  {
    "width": 30,
    "lines": [
      "⠀⠀⠀⠀⠀⠀⠀⢀⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⢀⣿⣿⣿⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⠀⣼⣿⣿⣿⡇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⢰⣿⣿⣿⣿⣇⠀⠀⠀⠀⢀⣤⣤⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⠀⣾⣿⣿⣿⣿⣿⠀⠀⠀⢠⣿⣿⣿⣇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⠀⢸⣿⣿⡇⢸⣿⣿⡆⠀⢠⣿⣿⣿⣿⣿⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⠀⢀⣿⣿⡿⠀⠈⣿⣿⣷⠀⣾⣿⣿⢹⣿⣿⡇⠀⠀⣠⣿⣿⣧⠀⠀⠀⠀",
      "⠀⠀⠀⣸⣿⣿⠇⠀⠀⢹⣿⣿⣾⣿⣿⠇⠀⣿⣿⣿⠀⣰⣿⣿⣿⣿⡆⠀⠀⠀",
      "⠀⠀⢠⣿⣿⡟⠀⠀⠀⠀⢿⣿⣿⣿⠏⠀⠀⢸⣿⣿⣧⣿⣿⡟⢿⣿⣿⡀⠀⠀",
      "⠀⠀⣼⣿⣿⠃⠀⠀⠀⠀⠈⠻⠿⠏⠀⠀⠀⠀⢿⣿⣿⣿⡿⠁⠘⣿⣿⣧⠀⠀",
      "⠀⣰⣿⣿⡏⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⢿⣿⡿⠁⠀⠀⠹⣿⣿⣇⠀",
      "⢠⣿⣿⡟⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢻⣿⣿⡆",
      "⠈⠛⠛⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠙⠛⠁"
    ]
  },
  {
    "width": 15,
    "lines": [
      "⠀⠀⠀⢀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⢠⣿⣇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀",
      "⠀⠀⣾⣿⣿⠀⢀⣴⣦⠀⠀⠀⠀⠀⠀",
      "⠀⢰⣿⠙⣿⡆⣼⡿⣿⡀⢀⣤⡀⠀⠀",
      "⠀⣿⡏⠀⢹⣿⡿⠁⢿⣇⣾⣿⣷⠀⠀",
      "⣸⡿⠀⠀⠀⠙⠁⠀⠘⣿⡟⠀⢿⣇⠀",
      "⠿⠃⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠿⠂"
    ]
  },
  {
    "width": 8,
    "lines": [
      "⠀⠀⣤⠀⠀⠀⠀⠀",
      "⠀⣸⢿⢠⣶⠀⡀⠀",
      "⢀⡏⠈⠟⠘⣿⢻⡀",
      "⠘⠀⠀⠀⠀⠀⠀⠁"
    ]
  }
];
// END GENERATED BRAND ART

const WELCOME = "Atop the MagicMtn sandbox, do your most ambitious work";

export function providerLabel(provider) {
  return ({ aws: "AWS Bedrock", gcp: "Vertex AI", google: "Vertex AI", vertex: "Vertex AI", "vertex-ai": "Vertex AI", anthropic: "Anthropic", openai: "OpenAI", ollama: "Ollama", modal: "Modal", fireworks: "Fireworks", baseten: "Baseten" })[provider] || provider;
}

// Use Pi's public footer API so request IDs stay independent of display labels.
export function modelFooter(ctx, label, pi) {
  ctx.ui.setStatus("magicmtn", undefined);
  ctx.ui.setFooter((tui, theme, data) => {
    const unsubscribe = data.onBranchChange(() => tui.requestRender());
    const number = (value) => value < 1000 ? String(value)
      : value < 1000000 ? `${(value / 1000).toFixed(value < 10000 ? 1 : 0)}k`
      : `${(value / 1000000).toFixed(value < 10000000 ? 1 : 0)}M`;
    let totals;
    let previousLeaf;
    let previousSession;
    return {
      render(width) {
        const leaf = ctx.sessionManager.getLeafId();
        const session = ctx.sessionManager.getSessionId();
        if (!totals || leaf !== previousLeaf || session !== previousSession) {
          previousLeaf = leaf;
          previousSession = session;
          totals = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, cost: 0 };
          for (const entry of ctx.sessionManager.getEntries()) {
            const usage = entry.type === "usage" ? entry.usage
              : entry.type === "message" && ["assistant", "toolResult"].includes(entry.message.role) ? entry.message.usage
              : ["compaction", "branch_summary"].includes(entry.type) ? entry.usage : undefined;
            if (!usage) continue;
            for (const key of ["input", "output", "cacheRead", "cacheWrite"]) totals[key] += usage[key] || 0;
            totals.cost += usage.cost?.total || 0;
          }
        }
        const parts = [];
        for (const [key, prefix] of [["input", "↑"], ["output", "↓"], ["cacheRead", "R"], ["cacheWrite", "W"]]) {
          if (totals[key]) parts.push(`${prefix}${number(totals[key])}`);
        }
        if (totals.cost) parts.push(`$${totals.cost.toFixed(3)}`);
        const usage = ctx.getContextUsage();
        const percent = usage?.percent === null ? "?" : (usage?.percent || 0).toFixed(1);
        const context = `${percent}%/${number(usage?.contextWindow || ctx.model?.contextWindow || 0)}`;
        parts.push(usage?.percent > 90 ? theme.fg("error", context)
          : usage?.percent > 70 ? theme.fg("warning", context) : context);
        const left = truncateToWidth(parts.join(" "), width, "");
        const thinking = ctx.model?.reasoning ? ` • ${pi.getThinkingLevel() === "off" ? "thinking off" : pi.getThinkingLevel()}` : "";
        const right = truncateToWidth(stripTerminalSequences(label()).replace(/[\x00-\x1f\x7f-\x9f]/g, " ") + thinking, Math.max(0, width - visibleWidth(left) - 2), "");
        const cwd = ctx.sessionManager.getCwd();
        const home = process.env.HOME;
        const path = home && relative(home, cwd);
        let directory = home && (path === "" || (path !== ".." && !path.startsWith(`..${sep}`))) ? `~${path ? sep + path : ""}` : cwd;
        const branch = data.getGitBranch();
        if (branch) directory += ` (${branch})`;
        const name = ctx.sessionManager.getSessionName();
        if (name) directory += ` • ${name}`;
        // Context warnings and truncation can reset ANSI colors. Style the two
        // sides independently, as Pi does, so the model stays in the dim color.
        const remainder = " ".repeat(Math.max(0, width - visibleWidth(left) - visibleWidth(right))) + right;
        const lines = [theme.fg("dim", truncateToWidth(directory, width, "")),
          theme.fg("dim", left) + theme.fg("dim", remainder)];
        const statuses = [...data.getExtensionStatuses()].sort(([a], [b]) => a.localeCompare(b))
          .map(([, text]) => text.replace(/[\r\n\t]/g, " ").trim()).join(" ");
        if (statuses) lines.push(theme.fg("dim", truncateToWidth(statuses, width, "")));
        return lines;
      },
      invalidate() {},
      dispose: unsubscribe,
    };
  });
}

export default function workspaceStatus(pi) {
  const raw = process.env.MAGICMTN_WORKSPACE_INFO;
  if (!raw) return;
  const workspace = JSON.parse(raw);
  let cleanupWelcome;
  let dismissWelcome;
  const update = (_event, ctx) => {
    const model = ctx.model;
    const provider = model?.provider === "magicmtn" ? workspace.inference_provider : model?.provider;
    const inference = model ? `${model.name || model.id} (${providerLabel(provider || "MagicMtn")})` : "MagicMtn";
    modelFooter(ctx, () => `MagicMtn · computer ${workspace.id.slice(0, 8)} · ${inference}`, pi);
  };
  pi.on("session_start", (event, ctx) => {
    update(event, ctx);
    cleanupWelcome?.();
    if (ctx.mode !== "tui") return;
    if (ctx.sessionManager.getBranch().some((entry) => entry.type === "message"
      && ["user", "assistant"].includes(entry.message.role))) return;

    let showWelcome = true;
    let requestRender = () => {};
    const previousEditor = ctx.ui.getEditorComponent();
    const placeholderEditor = (tui, theme, keybindings) => {
      const editor = previousEditor?.(tui, theme, keybindings)
        ?? new CustomEditor(tui, theme, keybindings, { embedWorkingStatus: true });
      const render = editor.render.bind(editor);
      editor.render = (width) => {
        const lines = render(width);
        if (!showWelcome || editor.getText() || !lines[1] || stripTerminalSequences(lines[1]).trim()) return lines;
        const padding = Math.min(editor.getPaddingX?.() ?? 0, Math.max(0, Math.floor((width - 1) / 2)));
        const available = Math.max(0, width - padding * 2 - 1);
        if (!available) return lines;
        // Retain Pi's cursor cell and render the hint after it, never in input state.
        const marker = lines[1].includes(CURSOR_MARKER) ? CURSOR_MARKER : "";
        const prefix = " ".repeat(padding) + marker + renderFakeCursor(" ");
        const hint = ctx.ui.theme.fg("dim", truncateToWidth(WELCOME, available, ""));
        const content = prefix + hint;
        lines[1] = content + " ".repeat(Math.max(0, width - visibleWidth(content)));
        return lines;
      };
      return editor;
    };
    ctx.ui.setEditorComponent(placeholderEditor);

    // A component avoids Pi's ten-line limit for string-array widgets.
    ctx.ui.setWidget("magicmtn-welcome", (tui, theme) => {
      requestRender = () => tui.requestRender();
      const tip = `   ${theme.fg("accent", "Tip:")} Connect your GitHub and MCPs at https://control.magicmtn.ai/`;
      const tipText = new Text(tip, 0, 0);
      let measuring = false;
      const widget = {
        render(width) {
          if (measuring || !showWelcome) return [];
          // Measure Pi's native content with this widget omitted to avoid recursion.
          let occupied;
          measuring = true;
          try { occupied = tui.children.reduce((height, child) => height + child.render(width).length, 0); }
          finally { measuring = false; }
          const height = Math.max(0, tui.terminal.rows - occupied);
          const tips = tipText.render(width);
          const heading = [...tips, ""];
          const selected = LOGOS.find((logo) => logo.width <= width
            && heading.length + logo.lines.length <= height);
          if (!selected) {
            return tips.slice(0, height);
          }
          const logo = selected.lines;
          const logoPadding = " ".repeat(Math.max(0, Math.floor((width - selected.width) / 2)));
          // Braille cells provide fine dots; faint theme color softens the mark on any background.
          const artwork = logo.map((line) => logoPadding
            + `\x1b[2m${theme.fg("dim", truncateToWidth(line, width - logoPadding.length, ""))}\x1b[22m`);
          const content = artwork;
          const space = Math.max(0, height - heading.length - content.length);
          const above = Math.min(space, Math.floor((height - heading.length - logo.length) / 2));
          return [...heading, ...Array(above).fill(""), ...content, ...Array(space - above).fill("")];
        },
        invalidate() { tipText.invalidate(); },
      };
      return widget;
    });
    let unsubscribe;
    dismissWelcome = () => {
      if (!showWelcome) return;
      showWelcome = false;
      unsubscribe?.();
      unsubscribe = undefined;
      requestRender();
    };
    unsubscribe = ctx.ui.onTerminalInput((data) => {
      // Focus and terminal size/cursor reports are not keystrokes.
      if (!data || /^(?:\x1b\[(?:[IO]|\d+;\d+R|(?:4|6|8);\d+;\d+t))+$/.test(data)) return;
      dismissWelcome?.();
      // Leave input untouched so the first key or paste still reaches Pi.
    });
    cleanupWelcome = () => {
      unsubscribe?.();
      ctx.ui.setWidget("magicmtn-welcome", undefined);
      if (ctx.ui.getEditorComponent() === placeholderEditor) ctx.ui.setEditorComponent(previousEditor);
      dismissWelcome = undefined;
      cleanupWelcome = undefined;
    };
  });
  pi.on("agent_start", () => dismissWelcome?.());
  pi.on("session_shutdown", () => { cleanupWelcome?.(); });
  pi.on("model_select", update);
}
