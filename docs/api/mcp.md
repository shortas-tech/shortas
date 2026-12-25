# Use Shortas from AI assistants (MCP)

Shortas has a remote [MCP](https://modelcontextprotocol.io) server, so AI assistants such as Claude, Cursor and VS Code can create, update, search and analyze your short links for you.

The server's address is your Shortas API host followed by `/mcp`. The examples below use `https://api.example.com/mcp`; replace `api.example.com` with your API host. The dashboard's **AI assistants** page shows your address and these setup steps, ready to copy.

You sign in with your Shortas account. The assistant can then do what you can do in the dashboard, within your plan, and nothing more. You don't need an API key or a client ID: each assistant registers itself with Shortas the first time you connect.

## Before you start

- **Pro plan.** Using Shortas from an assistant is part of the Pro plan, and it is your own plan that counts, even in a workspace someone else owns. On other plans you can still connect, but every request is refused with a message that your plan does not include it.
- **Open the dashboard once.** Your first visit to the Shortas dashboard sets up your personal workspace, which the assistant uses by default. Until then, the assistant is told to ask you to open the dashboard.

## Signing in

Every client below opens the same sign-in flow the first time you connect:

1. Your browser opens the Shortas sign-in page. Sign in as usual, with your password or a linked social account.
2. Shortas asks whether to let the assistant **"Read and change your Shortas links and see their analytics"**. Choose **Yes**.
3. The browser hands you back to the assistant, which shows Shortas as connected.

The assistant stays signed in until you disconnect it or revoke its access (see [Disconnect](#disconnect)). If it ever asks you to sign in again, that's the same flow.

## Connect your assistant

### Claude.ai (web)

1. Open **Settings → Connectors** and choose **Add custom connector**.
2. Enter a name such as `Shortas` and the server address `https://api.example.com/mcp`, then choose **Add**.
3. Choose **Connect** next to the new connector and sign in.
4. In a chat, open the tools menu below the message box and make sure **Shortas** is switched on.

On Team and Enterprise plans, an organization owner adds the connector once under the organization's connector settings; each member then chooses **Connect** and signs in with their own Shortas account.

Connectors you add on Claude.ai are also available in the Claude mobile apps.

### Claude Desktop

Claude Desktop uses the same connectors as Claude.ai: add Shortas under **Settings → Connectors** in either one, and choose **Connect** to sign in. You don't need to edit `claude_desktop_config.json`; that file is for servers that run on your computer.

### Claude Code

Add the server, for all your projects:

```bash
claude mcp add --transport http --scope user shortas https://api.example.com/mcp
```

Then, in a Claude Code session, run `/mcp`, select **shortas** and choose **Authenticate** to sign in. Leave out `--scope user` to add it to the current project only.

### Cursor

Add the server to `~/.cursor/mcp.json` (all projects) or `.cursor/mcp.json` (one project):

```json
{
  "mcpServers": {
    "shortas": { "url": "https://api.example.com/mcp" }
  }
}
```

Then open Cursor's MCP settings, where Shortas shows that it needs you to sign in, and choose **Login**.

### VS Code (GitHub Copilot)

Run **MCP: Add Server** from the Command Palette and choose **HTTP**, or add the server to `.vscode/mcp.json` in your project:

```json
{
  "servers": {
    "shortas": { "type": "http", "url": "https://api.example.com/mcp" }
  }
}
```

Start the server from that file or the MCP server list, allow VS Code to sign in when it asks, and use the Shortas tools from Copilot Chat in agent mode.

### Other clients

Any client that supports remote MCP servers over **Streamable HTTP** with **OAuth sign-in** works: give it the server address and it does the rest.

A client that can only start servers on your computer (stdio) can reach Shortas through the [`mcp-remote`](https://www.npmjs.com/package/mcp-remote) bridge, which needs Node.js:

```json
{
  "mcpServers": {
    "shortas": { "command": "npx", "args": ["-y", "mcp-remote", "https://api.example.com/mcp"] }
  }
}
```

It opens the sign-in page in your browser the first time it runs.

## What it can do

| Tool | What it does |
|---|---|
| `list_workspaces` | Your workspaces, your role in each, and which is your personal one |
| `list_domains` | Verified domains you can use for new links in a workspace, including Shortas shared domains |
| `search_links` | Find links by text in the short path or destination, optionally only active or blocked ones; up to 100 per page |
| `get_link` | One link's short URL, destination, tags, conditional rules and status |
| `create_link` | Create a link, with a custom path or a generated one, optional tags and [conditional rules](#conditional-rules) |
| `bulk_create_links` | Create up to 100 links at once; all are created or none |
| `update_link` | Change a link's destination, tags or conditional rules |
| `get_link_stats` | A link's clicks over a date range (default the last 30 days): daily series and top countries, devices and browsers |
| `get_workspace_top_links` | A workspace's most-clicked links over a date range |
| `get_conversion_summary` | Conversions and revenue for a workspace or one link; needs conversion tracking on the workspace owner's plan |
| `get_plan_usage` | Your plan's limits and what you use: links, clicks this month, members, and which features are on |
| `get_qr_code` | A download link for the QR code you saved for a link in the dashboard |

The tools act in your personal workspace unless you name another one, for example "create it in the Marketing workspace".

Some things to ask:

- "Shorten https://example.com/spring-sale on shortas.space as /spring."
- "Create short links for these 20 URLs and tag them q4-campaign."
- "Which of my links got the most clicks this month?"
- "Point /spring at https://example.com/summer-sale instead."
- "Make /app send iPhone users to the App Store and Android users to Google Play."
- "Send 20% of /pricing's visitors to https://example.com/pricing-b."
- "How many more links can I create on my plan?"

Assistants usually ask before running a tool that changes something, such as creating or updating links. Read what they are about to do before you approve it.

## Conditional rules

A link can send some of its clicks somewhere else than its destination. Each rule has its own destination and one or more criteria:

| Criterion | Values |
|---|---|
| Countries | Two-letter country codes, such as `US`, `GB` or `DE` |
| Languages | The visitor's preferred browser language, as a two-letter code such as `en` or `de` |
| Operating systems | Such as `iOS`, `Android`, `Windows`, `macOS`, `Linux` or `ChromeOS` |
| Browsers | Such as `Chrome`, `Safari`, `Firefox` or `Edge`, on phones, tablets and computers. `Chrome Mobile` and `Mobile Safari` match only their mobile versions |
| Devices | `Desktop`, `Mobile` or `Tablet`, or models such as `iPhone`, `iPad` or `Mac`; a link's stats list the models its visitors use |
| Days of the week, days of the month, dates | In UTC |
| Percent | A share of the clicks that reach the rule, for A/B tests |

A rule matches a click when all of its criteria match. Rules are checked in order, and the first rule that matches decides. Clicks that match no rule go to the link's destination. A link can have up to 20 rules.

Changing rules replaces all of them, so the assistant reads the current rules first. Rules set up in the dashboard in ways these tools can't express, such as month or date ranges, are shown as stored; changing the rules through the assistant replaces them.

## Limits

- **Plan limits apply** as in the dashboard. When a limit is reached, the assistant is told which one, the limit and your usage, so it can tell you what to upgrade.
- **Roles apply**: in a shared workspace, Members can read links and stats; creating and changing links needs the Owner or Admin role.
- **Rate limit**: your assistants and your dashboard share one budget of 300 requests a minute.
- **QR codes** are designed and saved in the dashboard. The assistant can fetch a saved QR code but cannot create one.

The assistant cannot delete links, change their short path or domain, or manage domains, workspaces, members, invitations, conversions or plans. Use the dashboard for those. Nor can it block or unblock links: only a system administrator can.

## Troubleshooting

| What you see | What to do |
|---|---|
| "Your Shortas plan does not include using Shortas from AI assistants" | Upgrade to Pro, or ask your administrator. A workspace owner's Pro plan doesn't cover you. |
| "Your Shortas account is not set up yet" | Open the Shortas dashboard once, then ask again. |
| The sign-in page never opens, or the client says it can't register or authorize | Check the address ends in `/mcp` and starts with `https://`. The client must support OAuth sign-in for remote servers; otherwise use `mcp-remote`. |
| Signed in as the wrong Shortas account | Disconnect the assistant, sign out of Shortas in your browser, then connect again. |
| "Link not found" for a link you can see in the dashboard | The link is in another workspace: name the workspace, or ask the assistant to search for it first. |
| An error naming `routes` or `monthly_clicks` | Your plan's link or monthly click limit is reached. `get_plan_usage` shows the numbers and when the click count resets. |
| "Too many requests" | Wait a minute; the limit is shared with your open dashboard tabs. |

## Disconnect

Remove or disconnect Shortas in your assistant's settings (for Claude Code, `claude mcp remove shortas`).

To revoke an assistant's access on the Shortas side, open your Shortas account console (in the dashboard, **Settings → Security** links to it), go to **Applications**, and remove the assistant. It then has to ask for your consent again before it can act for you.
