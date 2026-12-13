# Tasks

## 1. Rust workflow

- [x] 1.1 Add `paths-ignore` (as in design.md) to both triggers of `.github/workflows/rust.yml`, and a `concurrency` group that cancels superseded pull request runs only; verify with `actionlint`

## 2. Image plan

- [x] 2.1 Move the 17 matrix entries from `docker-publish.yml` into `.github/images.json` (the fluvio-cli comment becomes a `note`); verify it parses and lists the same services, Dockerfiles and contexts as before
- [x] 2.2 Add `.github/scripts/image-plan.sh` that, given a base and head commit, prints the images to build as a JSON array and the images to retag; verify against real history: OpenSpec-only (`61c443d..c6aa27f`) builds nothing, the brand-icon range builds only `dashboard` and `landing`, a `redirect/` crate change builds the six redirect services, an empty base builds all 17, and a changed `images.json` builds all 17

## 3. Image workflow

- [x] 3.1 Rewrite `docker-publish.yml` as plan, build and retag jobs per design.md (base from the last successful run on `main`; `v*` tags and manual runs build all; retag with `docker buildx imagetools create`; queued concurrency); verify with `actionlint`, and that the build job's steps and tags match the old workflow's

## Workflow follow-up

- Run the image workflow once on `main` after merging (and after Actions billing is restored) and check that the plan, build and retag jobs behave as tested.
- Archive the change after merging.
