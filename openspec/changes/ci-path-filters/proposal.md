# Proposal

## Why

GitHub Actions minutes on this private repository ran out on 2026-12-13, and every job since has been refused for billing. The month's ~1,800 billed minutes (December 1–13) were largely spent on work that could not change anything: the `Rust` workflow builds and tests both Rust workspaces (~19 minutes) on every pull request push, even when only the UI, infrastructure or OpenSpec files changed, and every push to `main` rebuilds all 17 service images (17 to 190 minutes), even for an OpenSpec-only commit.

## What Changes

- The `Rust` workflow no longer runs when a push or pull request changes only files that cannot affect the Rust build or tests: `ui/`, `infra/`, `docs/`, `openspec/`, Markdown files, the licence, and the image-publishing workflow and its helper files.
- On a pull request, a new push cancels the `Rust` run still in progress for the older commit.
- The image workflow rebuilds only the images whose inputs changed since the last fully successful publish: the files each image's Dockerfile copies, the Dockerfile itself, and its build context's `.dockerignore`. Changes to the workflow or its helper files rebuild everything.
- Images that did not change are not rebuilt but still get the new commit's SHA tag (and `latest` on `main`), by pointing the tags at the image already published for that last successful commit. Pinning `IMAGE_TAG` to any `main` commit keeps working for every service.
- Version tags (`v*`) and manual runs still rebuild every image.
- The image list moves out of the workflow file into `.github/images.json`, so the build plan and the workflow read the same list.

## Capabilities

### New Capabilities
<!-- None. -->

### Modified Capabilities
<!-- None: CI tooling only; no product behaviour changes, so this change sets skip_specs. -->

## Impact

- `.github/workflows/rust.yml`, `.github/workflows/docker-publish.yml`.
- New `.github/images.json` and `.github/scripts/image-plan.sh`.
- Deploys (`infra/hetzner/`) are unaffected: every service still has an image for every `main` commit's SHA and for `latest`.
