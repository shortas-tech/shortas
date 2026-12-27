# Design

## Context

The dashboard stores a condition as an object with one key per rule, without `default_operator`. The management API keeps it in Postgres and sends it through `click-router-api` to the store that `click-router` reads. Evaluation happens only in `click-router/src/core/expression.rs`.

## Goals / Non-Goals

**Goals:** the evaluation matches the dashboard's words for links already saved; no condition is lost silently.

**Non-Goals:** nested groups, time zones, new kinds of rule.

## Decisions

**Fix the meaning in the router, not the stored data.** The words the customer chose are what is stored, so reading them correctly repairs every link at once. Converting data would have to be done in two stores and kept in step.

**An empty condition never matches.** With "all must match", an empty condition would match everyone. Conditions emptied by the API in the past exist, so this is checked separately, for any operator.

**Offered names are aliases for detected names.** An exact comparison (`eq`, `in`) with a name the dashboard offers also accepts the names the detector uses for the same thing, such as "Chrome Mobile" for Chrome. In-app browsers ("WebView") stay separate. `starts` and `ends` compare the detected name only, so rules built around the old behaviour keep working. Aliases live in the router so saved rules benefit. The alternative, storing detected names from the dashboard, would leave existing links broken.

**The kind of device is derived from system, browser and device**, by the same rules as the dashboard's statistics (`ui/dashboard/src/utils/deviceType.ts`), so a rule and the statistics agree. Android tablets whose browser does not say so count as Mobile in both.

**A random share of n is `lt: n`.** The draw is 0 to 99, so `lt: n` is exactly n percent.

**Dates get their own type** with `eq`, `gt`, `lt` and `in`. `starts` and `ends`, which were accepted for dates and treated as `eq`, are still read that way, because a policy that fails to parse is read as no policy at all.

**Unreadable conditions are refused while the request is parsed**, so both ways of sending conditions are covered.

## Risks / Trade-offs

- Links that depend on the wrong behaviour change → release note; count affected links before releasing to an environment with customers.
- Old router with new data, or the reverse, during a rollout → dates with `gt`/`lt` are refused by an old router API; release the three services together.

## Migration Plan

Deploy the router and router API, then the management API and dashboard. To roll back, deploy the previous images; stored conditions stay readable except dates with `gt` or `lt`, which the old API reads as no conditions.

A link whose "after" or "before" date was dropped cannot be repaired: the date was never stored. The dashboard marks its empty condition when the link is edited.
