---
title: Workspaces and roles
description: Keep links together and decide who can see and change them.
---

A workspace holds links and the people who work with them, for example one per client or campaign. You start with a personal workspace. Switch between workspaces at the top of the dashboard.

## Create a workspace and invite people

1. Open **Workspaces** and choose **Create Workspace**.
2. Choose the number of members beside it, and enter an email address under **Invite by email**.
3. Choose the **Role**, **Admin** or **User**, and choose **Invite**.

The invitation is valid for 7 days. The person accepts it in the email or under the bell in the dashboard, and signs up first if they have no account. You can take back a pending invitation with **Revoke invitation**.

## What each role can do

| | Owner | Admin | User |
|---|---|---|---|
| See links and statistics | Yes | Yes | Yes |
| Create, edit, move and delete links | Yes | Yes | No |
| Set up conversions | Yes | Yes | No |
| Invite and remove people | Yes | Yes | No |
| Change the workspace's name | Yes | Yes | No |
| Change roles | Yes | No | No |
| Swap what the plan suspended | Yes | No | No |
| Delete the workspace | Yes | No | No |

The Owner is whoever created the workspace. A User sees only the Owner and themselves in the list of members.

## Move a link to another workspace

1. Open **Routes** and open the menu of the link.
2. Choose **Move**, choose the workspace, and choose **Move** again.

The short link and its destination stay the same, and it keeps redirecting. People in the new workspace see the link with all its clicks. The dashboards of both workspaces keep counting each click where the link was at that time. Conversions of the new workspace cover the link from then on, and those of the old one no longer do.

You need to be Owner or Admin in both workspaces, and both need the same Owner. **Move** is missing when there is no such workspace.

## Delete a workspace

Only the Owner can delete a workspace, and only once it has no links. Move the links you want to keep and delete the others, also the blocked ones. Its conversions, API keys and members' access are deleted with it. You can't delete your personal workspace.

## Whose plan and domains count

In a workspace, the Owner's [plan](/plans/) decides how many links and members it can have, and whether conversions can be tracked, whoever is working in it. Links in it use the Owner's domains, or the shared ones.

## If something doesn't work

| What you see | What to do |
|---|---|
| "This invitation is no longer valid" | It was used, taken back, or is older than 7 days. Ask for a new one. |
| You can't invite anyone | Members and pending invitations together have reached the limit of the Owner's plan. Revoke an old invitation, or upgrade. |
| The workspace is read-only | The Owner's plan allows fewer workspaces. Its links keep working. The Owner can upgrade or swap it for another. |
| Your membership is suspended | The Owner's plan allows fewer members. Ask the Owner. |
| "This workspace still has 3 routes" | A workspace with links can't be deleted. Move or delete them first. If the workspace is read-only, upgrade or swap it first. |
| "This route isn't in …" | You opened the address of a link in another workspace. Switch at the top of the dashboard, and the link is shown. |
| You don't see a link | You may be in another workspace. Switch at the top of the dashboard. |
