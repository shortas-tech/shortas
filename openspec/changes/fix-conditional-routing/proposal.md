# Proposal

## Why

Conditional routing does not do what the dashboard says. A condition with several rules matches when any of them does, though its heading reads "all must match". "Greater than" and "less than" are reversed. Several values the dashboard offers never match. Customers send visitors to the wrong page without any sign of it.

## What Changes

- **BREAKING** A condition with several rules matches only when all of them match. A condition stored with an explicit `Or` keeps matching on any.
- **BREAKING** `gt` and `lt` compare the way they are named, for the random share, day of week, day of month and dates. `gt` and `lt` on dates leave out the date itself.
- Month rules are evaluated.
- Dates are read as `YYYY-MM-DD`, which the dashboard sends, as well as `YYYYMMDD`. "After" and "before" are stored; until now the API dropped them together with every other rule in the condition.
- Device type values (Desktop, Mobile, Tablet, Smartphone) match the kind of device. Names the dashboard offers match what the detector reports: macOS, ChromeOS, country UK, and Chrome, Firefox, Safari, Edge and Opera on phones as well as computers.
- The API refuses a condition it cannot read, instead of storing an empty one.
- The dashboard asks for at least one rule in each condition, offers GB instead of UK, no longer offers Brave (its browser identifies as Chrome) or the duplicate Smartphone, and starts a random rule at "less than 50".
- A malformed `Accept-Language` header can no longer make a language rule fail with an error.
- The customer guide describes the rules as they now work.

Out of scope: nested `and`/`or` groups, which no client writes and the router ignores; time zones (days and dates stay in UTC).

## Capabilities

### New Capabilities
- `conditional-routing`: how a link's conditions are evaluated, which rules and values exist, and how invalid conditions are handled.

### Modified Capabilities
- `mcp-server`: browsers and devices in a rule match on the same terms as in the dashboard.

## Impact

- **Existing links**: conditions already saved start behaving as the dashboard describes them, without being saved again. Links that rely on the reversed or any-match behaviour send visitors elsewhere.
- **Code**: `redirect/click-router` (evaluation), `redirect/shortas-common` and `redirect/click-router-api` (dates), `api` (dates, refusal, assistant rules), `ui/dashboard`, `ui/docs`.
- **Deployment**: router, router API and management API are released together. An assistant rule with a percentage changes from `gt` to `lt`; the assistant server is off in every hosted environment, so no stored rules need converting.
