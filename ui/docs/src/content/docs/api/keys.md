---
title: API keys
description: Create, rotate and revoke keys, and keep them safe.
---

A key acts as the person who created it, in one workspace. It can never do more than that person's [role](/workspaces/) allows at the moment.

## Create a key

Open **API keys** in the dashboard and choose **Create key**. You decide:

| Setting | Meaning |
|---|---|
| Name | What the key is for, so that you recognize it later |
| Permission | Read-only, or read and write. Members can only create read-only keys. |
| Last day | The key stops working after this day. Without one, it works until you revoke it. |

Copy the key at once. We store only a fingerprint of it, so nobody can show it to you again. If you lose it, rotate it.

You can have 10 keys in each workspace. Expired ones don't count.

## Rotate a key

Rotating gives a key a new secret and keeps its name, permission and expiry. Only the person who created the key can do it.

- **Keep the old key for 24 hours** when you rotate as a routine. Put the new key into your program during that time, and nothing is interrupted.
- **Stop the old key now** if someone else may have seen it.

If you rotate again within the 24 hours, the oldest key stops at once.

## Revoke a key

Revoking stops a key immediately and for good. You can revoke your own keys. The Owner and Admins can revoke every key of the workspace.

## Keep keys safe

- Use keys only on your servers, never in a public web page or an app. It would work, because the API answers web pages too, but every visitor could read the key and use it. Let the page ask your server, and your server ask the API.
- To [try the API in this guide](/api/#run-the-examples-here), use a read-only key with a last day.
- Keep them in environment variables or a secret store, not in your code.
- Create one key per program. Then you can revoke one without stopping the others.
- Choose read-only unless the program changes links.

## If a key has leaked

1. Rotate it and choose **Stop the old key now**, or revoke it.
2. Put the new key into your program.
3. Look through your links for changes you didn't make.

## When a key stops working

| What happened | What to do |
|---|---|
| It expired or was revoked | Create a new key |
| Its creator left the workspace | Someone else creates a new key. The old one stays invalid, even if the person comes back. |
| Its creator hasn't accepted new Terms | They open the dashboard and accept them. The key works again. |
| The Owner's plan no longer includes the API | The key works again after an upgrade. You don't need a new one. |
