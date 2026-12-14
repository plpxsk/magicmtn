---
title: Add a provider to the Registry
sidebar_label: Add a provider
description: Build a MagicMtn provider with the Rust SDK, document it, and submit your public GitHub repository for review.
---

Use the [MagicMtn Provider SDK](https://github.com/useMagicMtn/provider-sdk) to build a provider for inference, sandboxing, web search, or any combination of the three. Once you’ve tested and documented it, publish the source on GitHub and request a listing in the [Registry](https://magicmtn.ai/registry).

## Implement and test your provider

Start with the SDK’s [echo provider](https://github.com/useMagicMtn/provider-sdk/tree/main/examples/minimal-provider) to see how a host discovers a provider and sends requests. Implement the SDK contract for each capability you advertise.

- **Inference** (`InferenceBackend`) — Send a request to a model and check its response.
- **Sandboxing** (`SandboxBackend`) — Create a sandbox, run a command, and remove it.
- **Web Search** (`SearchEngineBackend`) — Run a query and check the result limit.

If your service requires credentials, use the [provider credential broker](../open-source/security.md#provider-credential-broker) and `ProviderSetup`. Keep secrets separate from connection options.

Test each capability with a MagicMtn installation or an SDK host. To try a local package before submitting it, stop the local server and [install the package from disk](../cli-reference/provider.md#install). Replace `./provider.tar.gz` with your package path.

```sh
magic provider install --file ./provider.tar.gz
magic provider list
```

## Document your provider

Your README should give a new user enough information to complete a first request. At a minimum, include each of the following.

- Explain what the provider does and which capabilities it supports.
- List supported platforms and any required software, accounts, or permissions.
- Show how to install and configure the provider. Use placeholders for secrets.
- Give a working example for each capability and describe the expected result.

Put source build, test, and packaging instructions in `CONTRIBUTING.md` and link to it from the README.

## Publish the source on GitHub

Make the repository public and include an open-source license in `LICENSE`. Open the repository link while signed out to check that reviewers can read the source, documentation, and license.

## Request a Registry listing

[Open a provider submission issue](https://github.com/useMagicMtn/provider-sdk/issues/new?template=provider-submission.yml) in the SDK repository. Use your provider’s name in the issue title and complete all four fields.

- **Author or organization** — Enter the individual or organization to credit in the Registry, such as `MagicMtn`.
- **Description** — Summarize what users can do with the provider. For example, “Run chat models and execute code in isolated Linux sandboxes.”
- **Capabilities** — Select every capability you support. The example above supplies both **Inference** and **Sandboxing**.
- **Public GitHub repository URL** — Link to the root of the provider repository, such as `https://github.com/your-org/your-provider`.

Submit the issue for review. The MagicMtn team uses the issue to follow up with you and publish the approved provider in the Registry.
