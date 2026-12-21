---
title: Control internet access with egress rules
sidebar_label: Egress
description: Learn what a MagicMtn Cloud computer can reach by default and how to allow package downloads for one task or a workspace.
---

Egress is network traffic leaving a computer. **New MagicMtn Cloud computers start with restricted internet access.** You can run tests on private code without giving every script in the project access to the whole internet.

## What can my computer reach?

Your agent can use the model and tools connected to its session, such as GitHub, [managed MCPs](./mcp.md), and web search. A script running on the computer can’t send your files directly to an arbitrary website, even when the agent can search the web.

An allowed service can still receive data. For example, an agent with permission to post a GitHub issue can include code in that issue. Connect only the tools and repositories the task needs.

## Allow npm for one task

New computers can’t reach package registries by default. If your project uses npm, ask your agent to allow it when creating a computer with [MagicMtn MCP](./magicmtn-mcp.md).

> Create a new MagicMtn computer with restricted internet access. Allow the npm registry, then run `npm ci` and `npm test` in my project.

If a dependency tries to download a file from a different site, that download can still fail. The npm grant covers the registry only.

## Allow npm for your workspace

If you use npm regularly, open your [workspace template](./templates.md) and add or edit the `[network]` section. Save the template, then start a new computer.

```toml
[network]
internet = "restricted"
packages = ["npm"]
```

New computers can now reach npm. An individual task can skip npm, but it can’t add other registries or request unrestricted access. To remove npm access, set `packages = []` and save the template again.

Existing computers keep the settings they started with.
