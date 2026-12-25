# Agent workflow template

Copy this short block into each IDE configuration checkout (`.cursor/rules/`, `.codex/AGENTS.md`, or `.copilot/`). Keep IDE configuration files in their own nested checkouts, not in this repository.

## Prompt snippet

```markdown
## itc-memory workflow

Use `get_cli_help` (MCP) only if you need command syntax, then call the installed `itc-memory` CLI through the shell with `--json` where supported.

1. **Start of session** — load existing project state before searching raw files:
   - `itc-memory project list --json` (if the project slug is unknown)
   - `itc-memory workflow state <project> --json`
   - `itc-memory context build <project> --task "<current task>" --max-bytes 8000 --json`
2. **During work** — prefer targeted lookups:
   - `itc-memory search "<query>" --project <project> --freshness current --json`
   - `itc-memory search-files "<literal>" --project <project> --json`
   - `itc-memory search-code "<query>" --project <project> --json`
   - `itc-memory symbols "<name>" --project <project> --json`
   - `itc-memory dependencies "<crate>" --project <project> --json`
   - `itc-memory lint-rust <project> --root-path <path> --json`
   - `itc-memory review-rust <project> --root-path <path> --changed --json`
3. **End of session** — write back what future agents need (do not leave durable decisions only in chat memory):
   - `itc-memory decision record <project> --title "<title>" --rationale "<why>"` (for validated decisions)
   - `itc-memory checkpoint record <project> --title "<title>" --summary "<what changed>" --next-steps "<next>"`
   - `itc-memory session finish <session-id>` (if you started a session)
```

## Planned follow-ups

- Retrieval feedback (`retrieval_id` + `feedback` command / piggybacked flag) is tracked in Epic #2 (#9, #10).
- Single-call `session wrap-up` with duplicate detection is tracked in #11.
- The decision on keeping MCP strictly CLI-discovery-only vs. adding narrow write tools is tracked in #12.
