# For a coding agent

No model was trained on Dyno. An agent that works in a project with `.dy`
files has to be told where the language is written down and how to check what
it wrote, and these files tell it. All three have the same text.

| for | file | where it goes in your project |
| --- | --- | --- |
| Codex, and whatever else reads `AGENTS.md` | [AGENTS.md](AGENTS.md) | `AGENTS.md`, or the end of yours |
| Claude Code | [claude/SKILL.md](claude/SKILL.md) | `.claude/skills/dyno/SKILL.md` |
| Cursor | [cursor/dyno.mdc](cursor/dyno.mdc) | `.cursor/rules/dyno.mdc` |

From the folder of your project, whichever you need:

```sh
from=https://raw.githubusercontent.com/dyno-lang/dyno/main/agents
curl -fsSL $from/AGENTS.md >> AGENTS.md
mkdir -p .claude/skills/dyno && curl -fsSL $from/claude/SKILL.md -o .claude/skills/dyno/SKILL.md
mkdir -p .cursor/rules && curl -fsSL $from/cursor/dyno.mdc -o .cursor/rules/dyno.mdc
```

## The compiler as tools

`dyno mcp` gives an agent `check`, `test`, `faults`, `safety`, `fmt`, `guide`
and `replay` as tools over the Model Context Protocol. None of them runs a
program. [mcp.json](mcp.json) is what Claude Code reads as `.mcp.json` in the
project and Cursor as `.cursor/mcp.json`. Codex has it in
`~/.codex/config.toml`:

```toml
[mcp_servers.dyno]
command = "dyno"
args = ["mcp"]
```

## What was tried

Claude Haiku and Claude Sonnet each got an empty folder with the compiler,
`AGENTS.md` and the six tasks of [experiments/models](../experiments/models),
and were told to do what the file says. One run each. Every first draft passed
the tests of its task, which a model doesn't see. That is an indication and no
measurement: the tasks are small, and without the file the same two models had
five and six of the six. Both said what in the file was unclear, and it has
that since.

The models read the file because they were told to. That an agent finds it by
itself, as a skill in Claude Code, a rule in Cursor or `AGENTS.md` in Codex,
was not tried.
