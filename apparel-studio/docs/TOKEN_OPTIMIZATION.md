# Tokens

A client puts the list of tools into every request to the AI model. A long list costs tokens all the time, even when no tool is used.

## What we do

- Five tools. `tools/list` has the name, one sentence and bare parameters.
- Details come from `get_schema`, once, when they are needed.
- Guides of skills are not in the list either. Only the first tool mentions where they are.
- Answers carry numbers and problems, never the geometry.

## Measured

`apparel-studio mcp --selftest`, tokens counted as characters / 4:

| | Characters | Tokens |
| --- | --- | --- |
| `tools/list` as sent | 1138 | 285 |
| the same five tools with full schemas | 4078 | 1020 |

The list is 3.6 times smaller than our own full schemas. A test fails when it grows over 400 tokens.

Against the 3 000 to 8 000 tokens that the assignment gives for servers with 26 to 31 tools it is 10 to 28 times smaller. We did not measure those servers ourselves.

The whole conversation does not get smaller by the same factor. A first generation usually also loads `get_schema("apparel-core")` and the schema of `generate_3d`, and the text of the conversation itself is not affected. The longer the conversation, the bigger the saving.

Some clients, Claude Code among them, can load tool schemas on demand by themselves. There the saving is smaller.

## In use

`logs/usage.jsonl` has the size of each `tools/list` and `tools/call`, without content. `apparel-studio info` sums it up. `tokens_saved` is the difference from the same five tools with full schemas, with `get_schema` calls counted against us. It can be negative in a short session. The server does not see how many times the client repeats the list, so the real saving is higher.
