# Documentation

For people who develop or operate Shortas. Read it here on GitHub or in your checkout.

| You want to | Read |
|---|---|
| Run Shortas on your machine | [Local setup](develop/setup.md) |
| Understand how it works | [Architecture](develop/architecture.md) |
| Change, build and test it | [Contributing](develop/contributing.md) |
| Choose where to run it, and go live | [Deployment](operate/deployment.md) |
| Give administrators access, and use their panel | [Admin panel](operate/admin-panel.md) |
| Look up a service's settings on AWS | [AWS settings](operate/aws-settings.md) |
| Handle an alarm on AWS | [AWS runbook](operate/aws-runbook.md) |

Steps for one deployment target are next to its files: [Hetzner on one server](../infra/hetzner-budget/README.md), [Hetzner on four servers](../infra/hetzner/README.md) and [AWS](../infra/aws/terraform/README.md).

Customers have [a guide of their own](../ui/docs/README.md). Until it covers them too, these stay here: [API](api/index.md) and [AI assistants](api/mcp.md).

## Where text belongs

Every fact has one home. Other pages link to it.

| What | Where |
|---|---|
| How to build, run and configure one service | the README in its directory |
| How services work together, and why | [Architecture](develop/architecture.md) |
| Steps for one deployment target | the README in its `infra/` directory |
| What holds for every target | [Deployment](operate/deployment.md) |
| What a feature must do | `openspec/specs/` |

Link to files, such as `../operate/deployment.md`, and never start a link with `/`: that works on a website but not on GitHub. Every pull request runs a check of all links and headings. To run it yourself:

```bash
.github/scripts/check-docs.py
```

## Images

Diagrams are SVG files in [`images/`](images), never drawings made of text characters; the check refuses those. Use a table for a list of files.

- **To change a word,** edit the SVG's text. Change its `<desc>` too, which screen readers use.
- **To change the layout,** have agy draw it again (`.claude/skills/agy-explore`). Give it the facts in words, `ui/DESIGN.md` and the current image, but no code, settings or addresses, because it sends what it reads to an outside service.
- **Every image** has an opaque light background, so it is readable in GitHub's dark mode, and loads nothing from outside.
- Leave out ports and limits: they change more often than a drawing does.
- `click-journey.png` is a picture of [`click-journey.html`](develop/click-journey.html), 1440 pixels wide. Take it again when that page changes.

See [a missing page](develop/does-not-exist.md).

```text
+--------+     +--------+
| Router | --> | Stream |
+--------+     +--------+
```
