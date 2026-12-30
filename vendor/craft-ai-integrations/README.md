# From craft-ai-integrations

Two files of CraftDeck's agent connection were copied from `craft-ai-integrations`
(crate `craft-ai-mcp`), revision `d94a3593adcff504eaaad9e5aee4c84fd2f07a72`, licensed
`MIT OR Apache-2.0` (the two license files here):

| CraftDeck file | Original |
|---|---|
| `src/hub/child.rs` | `crates/app/ai-mcp/src/apps/child.rs` (talking to one app's own connection) |
| `src/hub/stdio.rs` | `crates/app/ai-mcp/src/stdio.rs` (one message per line on stdin/stdout) |

Both were changed a little to fit CraftDeck (names, imports, tests); the rest of CraftDeck's hub
(`src/hub/mod.rs`) is its own.
