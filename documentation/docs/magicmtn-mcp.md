---
title: MagicMtn MCP
description: Connect your coding agent to MagicMtn Cloud so it can run commands on a remote Linux computer.
---

import Tabs from '@theme/Tabs';
import TabItem from '@theme/TabItem';

With MagicMtn MCP, your agent can request cloud compute directly. It can start any number of cloud computers (sandboxes/VMs) running Linux (Windows and macOS coming soon) and run code and programs in it. It can also start other agents in them that use MagicMtn-managed inference.

## Add to your agent<span id="connect-your-agent" />

Add the MagicMtn MCP to the coding agent you already use and after authenticating with your MagicMtn Cloud account, your agents can start creating computers on-demand:

<Tabs groupId="magicmtn-mcp-client" queryString="client">
<TabItem value="claude-code" label="Claude Code" default>

Run this in your project directory.

```sh
claude mcp add --transport http magicmtn https://mcp.magicmtn.ai/mcp
claude mcp login magicmtn
```

This registers MagicMtn for the current project. To use it across all your projects, add `--scope user` to the first command.

</TabItem>
<TabItem value="codex" label="Codex">

```sh
codex mcp add magicmtn --url https://mcp.magicmtn.ai/mcp
codex mcp login magicmtn
```

After approving access in your browser, start a new Codex session.

</TabItem>
<TabItem value="pi" label="Pi">

```sh
pi mcp add magicmtn --url https://mcp.magicmtn.ai/mcp
pi mcp login magicmtn
```

After approving access in your browser, start a new Pi session.

</TabItem>
<TabItem value="cursor" label="Cursor">

Open or create `~/.cursor/mcp.json`. Add `magicmtn` alongside your existing servers.

```json
{
  "mcpServers": {
    "magicmtn": {
      "url": "https://mcp.magicmtn.ai/mcp"
    }
  }
}
```

In Cursor settings, open **Tools & MCP** and connect **magicmtn** to sign in.

</TabItem>
<TabItem value="antigravity" label="Antigravity">

```sh
agy mcp add --type http magicmtn https://mcp.magicmtn.ai/mcp
```

In Antigravity CLI, open `/mcp`, select **magicmtn**, and choose **Authenticate**.

In the Antigravity IDE, open **MCP Servers → Manage MCP Servers → View raw config**. Under `mcpServers`, add a `magicmtn` entry with `serverUrl` set to `https://mcp.magicmtn.ai/mcp`.

</TabItem>
</Tabs>

Ask your agent to list the available MagicMtn computer templates to check the connection.

## Example prompts

Ask your agent to use a MagicMtn computer for any of these tasks.

<details open id="run-a-command-and-read-a-file">
<summary>Run a command and read a file</summary>

> Create a MagicMtn computer and run `uname -s > os.txt` on it. Read back `os.txt`, show me its contents and the command’s exit code, then terminate the computer.

The file should contain `Linux` and the exit code should be `0`.

</details>

<details>
<summary>Debug a flaky Playwright test</summary>

Our React checkout test failed twice in CI and passes on my laptop. Run it 30 times in Chromium. Keep the trace and screenshot from the first failure and tell me which step timed out.

</details>

<details>
<summary>Check a Django migration on PostgreSQL</summary>

Apply this branch’s migration to a fresh Postgres database with our test fixtures. Include customers who have never placed an order. Show me how many rows were backfilled and whether any customers ended up with the wrong value.

</details>

<details>
<summary>Test an npm package before publishing</summary>

Run `npm pack` on my changes. Install the tarball in a fresh TypeScript project and try the import from our README. Run `tsc --noEmit --strict` to check that the package includes the type declarations.

</details>

<details>
<summary>Reproduce a CSV import bug in FastAPI</summary>

A customer’s CSV fails to import on Python 3.11. Use this anonymized sample and the dependency versions from their bug report. Find the smallest CSV that still fails and bring back a regression test.

</details>

<details>
<summary>Benchmark an invoice parser</summary>

Run the invoice parser from `main` and from my branch on the same computer, using the same 10,000 invoices. Compare runtime and peak memory, and check that both versions produce the same totals.

</details>

<details>
<summary>Compare two prompts for routing support tickets</summary>

I changed the prompt our Python service uses to route support tickets. Run both versions against our 200 labeled examples using our inference provider. Show me which tickets the new prompt now routes correctly and which ones it started getting wrong.

</details>

## Return to a running command

For longer tasks, ask your agent to start the command, give you the computer ID and execution ID, and leave the computer running. The command continues if you close your agent. In a new session, give the agent both IDs and ask for the status, output, and exit code.

Retrieve any files you want to keep, then ask the agent to terminate the computer to stop compute charges.
