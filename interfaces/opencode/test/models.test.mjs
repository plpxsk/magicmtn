import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// Execute the plugin against the public registration API without account access.
const source = readFileSync(new URL("../index.js", import.meta.url), "utf8")
  .replace('import { Model, Plugin, Provider } from "@opencode/plugin";', `
const Plugin = { define: (value) => value };
const Provider = { ID: { make: (id) => id }, Info: { empty: () => ({}) } };
const Model = { ID: { make: (id) => id }, Info: { default: (_provider, id) => ({ id, capabilities: {} }) } };`)
  .replace('import { executable, magic } from "./magic.js";', `
const executable = '/magic';
async function magic(args) {
  if (args[1] === 'account') return { signed_in: true };
  if (args[1] === 'catalog') return { models: [
    { id: 'gemini-uuid', display_name: 'Gemini 4 Carbon', provider: 'gcp' },
    { id: 'kimi-uuid', display_name: 'Kimi K3.1 Pro', provider: 'fireworks' },
  ] };
  return { baseUrl: 'https://example.test/v1/agent', api: 'openai-completions', apiKey: 'scoped', expiresIn: 120, models: [{ id: args.at(-1) }] };
}`);
const { default: plugin } = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}`);

test("native OpenCode model names include inference providers and retain routing IDs", async () => {
  let registered;
  let requestHook;
  const cleanup = await plugin.setup({
    mcp: { async transform() {} },
    provider: { async transform(fn) { fn({ add(value) { registered = value; } }); } },
    session: { async hook(_name, fn) { requestHook = fn; } },
  });
  try {
    assert.equal(registered.info.name, "MagicMtn");
    assert.deepEqual(registered.models.map(({ id, name }) => ({ id, name })), [
      { id: "gemini-uuid", name: "Gemini 4 Carbon (Vertex)" },
      { id: "kimi-uuid", name: "Kimi K3.1 Pro (Fireworks)" },
    ]);
    const event = { model: { id: "gemini-uuid" }, request: new Request("https://placeholder.test", { method: "POST", body: JSON.stringify({ model: "gemini-uuid" }) }) };
    await requestHook(event);
    assert.equal(event.request.url, "https://example.test/v1/agent/chat/completions");
    assert.equal((await event.request.json()).model, "gemini-uuid");
  } finally {
    cleanup();
  }
});
