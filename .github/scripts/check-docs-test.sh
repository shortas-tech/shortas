#!/bin/bash
# Tests check-docs.py on small repositories of its own.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
git init -q "$T"; mkdir -p "$T/docs/sub"
touch "$T/docs/image.png"
printf '# Other page\n\n## Two words & more\n\n## Twice\n\n## Twice\n' > "$T/docs/sub/other.md"
failed=0
run() { cat > "$T/docs/page.md"; out=$(python3 "$here/check-docs.py" "$T" 2>&1); }
ok() { if [ "$2" = 1 ]; then echo "ok   $1"; else echo "FAIL $1"; echo "$out" | sed 's/^/     /'; failed=1; fi; }
accepts() { run; ok "accepts $1" "$([[ "$out" == *", 0 problems" ]] && echo 1)"; }
refuses() { run; ok "refuses $1" "$([[ "$out" == *"docs/page.md:$2: "*"$3"* && "$out" == *", 1 problems" ]] && echo 1)"; }

accepts "good links" <<'M'
# Page
[file](sub/other.md) [heading](sub/other.md#two-words--more) [second](sub/other.md#twice-1) [here](#page)
[web](https://example.com/x) [mail](mailto:a@example.com) [folder](sub) ![image](image.png)
[![picture](image.png)](sub/other.md) `[code](nothing.md)`
[ref]: sub/other.md
<img src="image.png" alt="">
M
accepts "ordinary code" <<'M'
```rust
fn f(a: u8) -> u8 { a | 1 } // --> comment
```
```bash
ls | wc -l   # [x](nothing.md)
```
```
{service="a"} |= "ERROR"
```
| A | B |
|---|---|
M
refuses "a missing file" 1 "doesn't exist" <<< '[x](nothing.md)'
refuses "a missing image" 1 "doesn't exist" <<< '![x](nothing.png)'
refuses "a missing image inside a link" 1 "doesn't exist" <<< '[![x](nothing.png)](sub/other.md)'
refuses "a missing heading" 1 "no such heading" <<< '[x](sub/other.md#nothing)'
refuses "a missing reference" 1 "doesn't exist" <<< '[x]: nothing.md'
refuses "a link from the root" 1 'starts with "/"' <<< '[x](/docs/sub/other.md)'
refuses "arrows made of text" 1 "diagram made of text" <<< $'```\nvisitor --> router\n```'
refuses "boxes made of text" 1 "diagram made of text" <<< $'```text\n+-----+\n| box |\n+-----+\n```'
refuses "box characters" 1 "diagram made of text" <<< $'```\n├── src\n```'
exit $failed
