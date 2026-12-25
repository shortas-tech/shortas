# Tasks

## 1. Router

- [x] 1.1 Match all rules by default, any with an explicit `Or`, and never an empty condition
- [x] 1.2 Correct `gt` and `lt`, evaluate months, read both date formats
- [x] 1.3 Match the names the dashboard offers and the kinds of device
- [x] 1.4 Keep malformed headers and values from causing an error
- [x] 1.5 Tests for every rule kind, with real browser identifications

## 2. APIs

- [x] 2.1 Carry dates with `gt` and `lt` from the management API to the router's store
- [x] 2.2 Refuse unreadable conditions
- [x] 2.3 Write assistant percentages as `lt` and update the assistant tool descriptions

## 3. Dashboard and guide

- [x] 3.1 Ask for a rule in each condition, correct the offered values and the random rule's start value
- [x] 3.2 Rewrite the guide's routing rules page without the known limits

## 4. Verification

- [x] 4.1 Check the rules with real clicks on the local stack, set through the dashboard
- [x] 4.2 Count the links each hosted environment has whose behaviour changes: not needed, the product is not in production yet (decided 2026-12-25)
