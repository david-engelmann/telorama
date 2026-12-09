# HOL Guard Policy for telorama

[HOL Guard](https://github.com/hashgraph-online/hol-guard) reviews high-impact MCP tool calls before a coding agent executes them.

All ten `telorama-mcp` tools perform offline, deterministic validation, trace/session inspection, diffing, and SVG/MCP Apps rendering (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`, `openWorldHint: false`) with zero network egress, so [`policy.json`](policy.json) maps every tool to the `read` (`inherit`) tier.
