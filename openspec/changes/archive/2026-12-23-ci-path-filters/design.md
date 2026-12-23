# Design

## Context

See proposal.md for why. Current state:

- `rust.yml` runs `make build` and `make test` (both Rust workspaces) on every push to `main` and every pull request to `main`. Nothing in `api/`, `workers/` or `redirect/` reads files under `ui/`, `infra/`, `docs/` or `openspec/`.
- `docker-publish.yml` has a 17-entry matrix (service, Dockerfile, context) and builds and pushes every image on every push to `main`, on `v*` tags and on manual runs. Each image is tagged with the commit SHA, and on `main` also `latest`.
- Deploys default to `IMAGE_TAG=latest`, but `infra/hetzner/README.md` documents pinning `IMAGE_TAG` to one value for all services, for upgrades and rollbacks. So every service must keep an image for every `main` commit's SHA.
- Every matrix Dockerfile uses only single-line, shell-form `COPY` (no `ADD`, no continuation lines, no JSON form). Stage copies use `COPY --from=`.
- The repository is private on a plan without branch protection, so no status check is required for merging.

## Goals / Non-Goals

**Goals:**
- Spend no minutes on builds whose inputs did not change.
- Keep the tagging contract: every image has `:<sha>` for every `main` commit (and `:latest`).
- Keep the list of an image's inputs in one place that cannot drift: its Dockerfile.

**Non-Goals:**
- Per-crate dependency tracking inside a Rust workspace: an image rebuilds when anything its Dockerfile copies changes, even if its own binary would not.
- Changing what the builds do, their caches or runners.

## Decisions

**`Rust`: workflow-level `paths-ignore`.** Skipping at the trigger costs zero minutes. The usual risk, a required status check left pending forever, does not apply, because this repository has no branch protection. If branch protection is added later, this should become a job-level skip. Ignored: `ui/**`, `infra/**`, `docs/**`, `openspec/**`, `**/*.md`, `LICENSE`, `.github/workflows/docker-publish.yml`, `.github/images.json`, `.github/scripts/**`. An ignore list rather than an include list, so a new top-level folder triggers the build until someone decides otherwise.

**`Rust`: cancel superseded PR runs.** `concurrency` grouped by pull request number with `cancel-in-progress` only for `pull_request` events. Pushes to `main` each finish.

**Images: a plan job, then build and retag jobs.**

```
plan ──> build  (matrix = images whose inputs changed)
   └───> retag  (one job: re-point tags of unchanged images)
```

- *Base commit:* the head SHA of the most recent successful run of this workflow on `main`, from the Actions API (`actions: read`). A successful run means every image has a `:<base>` tag. Comparing against the last success, not the previous push, means a failed or refused run (as on 2026-12-13) never lets a change slip by unbuilt. No base, a base missing from history, a `v*` tag or a manual run: rebuild everything.
- *An image's inputs:* `.github/scripts/image-plan.sh` reads each `COPY` line without `--from` from the image's Dockerfile, takes all arguments but the last as sources relative to the build context, and adds the Dockerfile and `<context>/.dockerignore`. These become git pathspecs (globs such as `package*.json` work as written). The image is rebuilt if `git diff --name-only <base> <head> -- <pathspecs>` is non-empty, or if `.github/images.json`, the workflow or the script changed. A Dockerfile shape the script cannot parse (`ADD`, a continuation line, JSON form) makes it rebuild that image and print a warning, rather than guess.
- *Unchanged images:* one `retag` job runs `docker buildx imagetools create` per image, pointing `:<sha>` (and `:latest` on `main`) at the existing `:<base>` manifest. No layers are pulled or rebuilt; it takes seconds for all of them.
- *Shared image list:* `.github/images.json` holds the matrix entries. The plan job emits the subset to build as JSON for `matrix: fromJSON(...)`. The fluvio-cli explanation moves into a `note` field of its entry.
- *Concurrency:* image runs on the same ref queue (`cancel-in-progress: false`), so two plans never race to tag the same images.

Alternative considered: a third-party paths-filter action with a hand-written path list per image. It would duplicate each Dockerfile's `COPY` list in YAML and silently go stale; deriving from the Dockerfile keeps one source of truth.

## Risks / Trade-offs

- [A Rust image is rebuilt when a sibling crate changes, since images in a workspace copy the whole workspace] → Accepted; it still skips UI, infra, docs and OpenSpec changes, which are most of the saving, and it matches what the image actually contains.
- [The plan job always runs on `main`, about one billed minute, plus the retag job] → Two to three minutes for a docs-only merge instead of about 100.
- [A Dockerfile later gains an `ADD` or multi-line `COPY`] → The script rebuilds that image and warns, so the failure mode is a wasted build, never a stale image.
- [The base run's images were deleted from GHCR] → `imagetools create` fails, the run fails, and the next run falls back to an older successful base, rebuilding what changed since. A manual run rebuilds everything.

## Migration Plan

Merge to `main`. The first run finds the last successful run (`61c443d` at the time of writing) as its base. Rollback is a revert.
