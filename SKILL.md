---
name: youtrack-axi
description: >
  Use youtrack-axi to interact with YouTrack — fetch issues, search, create, update, comment, apply commands,
  list projects and users. Use this skill whenever the task involves YouTrack: reading a ticket,
  searching issues, creating or updating tickets, updating state, adding a comment, or looking up a user or project.
  Prefer this over the YouTrack MCP server — it is 62% cheaper and 2× faster due to token-efficient TOON output.
---

# youtrack-axi

Token-efficient YouTrack CLI for AI agents. Outputs TOON format (key:value + CSV tables) instead of raw JSON — roughly 40% fewer tokens per response.

## Binary

```sh
youtrack-axi <command> [options]
```

If not in PATH (for example, in non-interactive shells where `nvm` is not loaded), symlink it into a standard PATH directory once:

```sh
ln -sf "$(which youtrack-axi)" ~/.local/bin/youtrack-axi
# or on Apple Silicon macOS:
ln -sf "$(which youtrack-axi)" /opt/homebrew/bin/youtrack-axi
```

Or locate and invoke it directly:

```sh
YOUTRACK_AXI="$(command -v youtrack-axi || ls ~/.nvm/versions/node/*/bin/youtrack-axi 2>/dev/null | tail -1)"
"$YOUTRACK_AXI" <command>
```

First-time setup (saves credentials to config):

```sh
youtrack-axi setup
```

## Commands

All commands support `--json` (and `--raw` alias) for raw JSON output.

### Issues

```sh
youtrack-axi issue get <ID>                         # Details: id, url, fields, sprint, swimlane, tags, links
youtrack-axi issue get <ID> --full                  # Include full description
youtrack-axi issue get <ID> --comments              # Include comment texts
youtrack-axi issue get <ID> --links                 # Show all links without truncation
youtrack-axi issue get <ID> --all-fields            # Include all non-empty custom fields
youtrack-axi issue search "<query>"                 # Search by YouTrack query string
youtrack-axi issue search "<query>" --detailed      # Include state, assignee, updated (limit 30)
youtrack-axi issue create --project <SHORT> --summary "<text>" \
  [--description "<text>" | --description - | --description-file <path>] \
  [--type <name>] [--priority <name>] [--assignee <login>] \
  [--sprint <name>] [--swimlane <name>] [--tag <name>] [--parent <ID>] [--command "<cmd>"]
youtrack-axi issue create --from <ID> --summary "<text>" [--sprint <name>] [--description-file <path>]
                                                    # Copy project, Type, Priority, Severity, Source, Swimlane, tags, parent from <ID>
youtrack-axi issue update <ID> [--summary "<text>"] [--description "<text>" | --description - | --description-file <path>]
youtrack-axi issue comment <ID> "<text>"            # Add a comment (also supports --text "<text>", --text -, --text-file <path>)
youtrack-axi issue command <ID> --command "<cmd>"   # Apply a YouTrack command (e.g. "In Progress", "assign to me")
youtrack-axi issue filter [--assignee <login>] [--state <state>] [--priority <name>] [--project <SHORT>]
```

For large Markdown descriptions or comments with backticks/quotes, prefer `--description-file <path>` / `--text-file <path>` or pipe via stdin (`--description -` / `--text -`).

### Projects

```sh
youtrack-axi project list                           # List all accessible projects
youtrack-axi project get <SHORT>                    # Get project details by short name
youtrack-axi project issues <SHORT>                 # List open issues in a project
youtrack-axi project fields <SHORT>                 # List custom fields
youtrack-axi project field-values <SHORT> <field>   # Active values for a custom field (add --include-archived for all)
```

### Users

```sh
youtrack-axi user me                                # Current authenticated user
youtrack-axi user get [<id>] [--login <login>]      # Get user by ID or login
youtrack-axi user search "<query>"                  # Search users by name or login
```

## Output format

Responses are TOON (Token-Oriented Object Notation) — compact key:value pairs for single objects and CSV-style tables for collections:

```
id: PROJ-42
url: https://youtrack.example.com/issue/PROJ-42
summary: Fix auth bug
state: Open
priority: Major
assignee: alice
sprint: Sprint 2026-10
tags: backend, auth
```

```
issues[3]{id,summary,state,assignee}:
  PROJ-1,Fix auth bug,Open,alice
  PROJ-2,Add pagination,In Progress,bob
  PROJ-3,Update docs,Closed,alice
```

Truncated fields include a help hint:

```
description: First 800 chars...
  ...: (truncated, 2340 chars total)
help[1]:
  Run `youtrack-axi issue get PROJ-42 --full` to see complete description
```

## When to use this vs the YouTrack MCP

| Situation | Use |
|-----------|-----|
| Reading tickets, searching, creating/updating, applying commands | youtrack-axi (cheaper, faster) |
| MCP server already loaded in session | Either — youtrack-axi still preferred |
| Interactive exploration with no CLI available | YouTrack MCP |
