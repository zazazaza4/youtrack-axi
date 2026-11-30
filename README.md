# youtrack-axi

Token-efficient YouTrack CLI for AI agents. Outputs [TOON](https://toonformat.dev/) (key:value + CSV tables) instead of raw JSON — ~40% fewer tokens per response.

## Install

```sh
npm install -g youtrack-axi
```

If you use `nvm` and run `youtrack-axi` from non-interactive AI agent shells (where `nvm` is not loaded), symlink the binary into a directory on your default `PATH`:

```sh
ln -sf "$(which youtrack-axi)" ~/.local/bin/youtrack-axi
# or on Apple Silicon macOS:
ln -sf "$(which youtrack-axi)" /opt/homebrew/bin/youtrack-axi
```

Or run without installing:

```sh
npx youtrack-axi <command>
```

## Setup

```sh
youtrack-axi setup
```

Saves your YouTrack base URL and token to config. Run once before using other commands.

## Commands

Every command supports `--json` (and `--raw` alias) for raw JSON output.

### Issues

```sh
youtrack-axi issue get <ID>                         # Issue details (id, url, fields, sprint, swimlane, tags, links)
youtrack-axi issue get <ID> --full                  # Include full description
youtrack-axi issue get <ID> --comments              # Include comment texts
youtrack-axi issue get <ID> --links                 # Show all links
youtrack-axi issue get <ID> --all-fields            # Include all non-empty custom fields
youtrack-axi issue search "<query>"                 # Search by YouTrack query string
youtrack-axi issue search "<query>" --detailed      # Include state, assignee, updated
youtrack-axi issue create --project <SHORT> --summary "<text>" \
  [--description "<text>" | --description - | --description-file <path>] \
  [--type <name>] [--priority <name>] [--assignee <login>] \
  [--sprint <name>] [--swimlane <name>] [--tag <name>] [--parent <ID>] [--command "<cmd>"]
youtrack-axi issue create --from <ID> --summary "<text>" [--sprint <name>]
youtrack-axi issue update <ID> [--summary "<text>"] [--description "<text>" | --description - | --description-file <path>]
youtrack-axi issue comment <ID> "<text>"            # Add a comment (or --text "<text>", --text -, --text-file <path>)
youtrack-axi issue command <ID> --command "<cmd>"   # Apply a command (e.g. "In Progress")
youtrack-axi issue filter [--assignee <login>] [--state <state>] [--priority <name>] [--project <SHORT>]
```

### Projects

```sh
youtrack-axi project list                           # List all accessible projects
youtrack-axi project get <SHORT>                    # Get project by short name
youtrack-axi project issues <SHORT>                 # List open issues in a project
youtrack-axi project fields <SHORT>                 # List custom fields
youtrack-axi project field-values <SHORT> <field>   # Active values for a custom field (--include-archived for all)
```

### Users

```sh
youtrack-axi user me                                # Current authenticated user
youtrack-axi user get [<id>] [--login <login>]      # Get user by ID or login
youtrack-axi user search "<query>"                  # Search users by name or login
```

## Agent skill

Install as a Claude Code / Codex skill so your AI agent knows to use this CLI for YouTrack tasks:

```sh
skills add https://github.com/zazazaza4/youtrack-axi --global
```

## Why

Standard YouTrack MCP responses are verbose JSON. `youtrack-axi` outputs TOON — compact structured text that costs ~62% fewer tokens while staying fully readable by agents.

| Metric | youtrack-axi | YouTrack MCP |
|--------|-------------|--------------|
| Avg cost per task | $0.072 | $0.191 |
| Avg turns | 2.1 | 10.1 |
| Avg duration | 34.8s | 72.1s |
| Success rate | 98% | 91% |

## License

MIT
