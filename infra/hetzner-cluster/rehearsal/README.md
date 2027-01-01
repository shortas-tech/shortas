# Rehearsal

Tries the whole cluster on rented servers before the real one is ordered: set it up, back it up, grow from one server to three while links are being opened, and switch one off. It answers what a development computer can't: from which address Hetzner's load balancers connect, whether backups reach the other location, and whether growing loses clicks.

It takes about 2 hours, most of it waiting. Everything is paid by the hour, **until `destroy` has said that nothing is left**. Servers that are switched off cost the same.

## What to rent

Prices without VAT in Helsinki, read on 2027-01-01. The script shows today's before you confirm.

| | Per hour |
|---|---|
| 1, later 3 servers CPX42 (8 shared processors, 16 GB) | € 0.095 each |
| 2 load balancers LB11 | € 0.012 each |
| Object Storage, for all buckets together | € 0.010 |
| **All, with three servers** | **€ 0.32** |

So an afternoon is about € 2, and a forgotten day € 8. If the CPX42 can't be had, these will also do, in this order:

| Type | Processors, memory | All, with three servers |
|---|---|---|
| CCX23 | 4 of its own, 16 GB | € 0.39 |
| CPX52 | 12 shared, 24 GB | € 0.45 |
| CPX62 | 16 shared, 32 GB | € 0.57 |
| CCX33 | 8 of its own, 32 GB | € 0.60 |

CX types are cheaper and work too, but have been sold out for months. CAX types don't work: our images aren't made for Arm.

## Before you start

1. **Images:** create a [classic token](https://github.com/settings/tokens) on GitHub with only the permission `read:packages`. Our images are private and stay so.
2. **Projects:** create two in [Hetzner's Console](https://console.hetzner.com/), such as `rehearsal` and `rehearsal-backups`. **Never use those of the real environment:** `destroy` deletes what it finds of the rehearsal, and a key opens its whole project.
3. **Limit:** the account must allow three servers with 24 processors in all, and two load balancers. See Limits in the Console. Hetzner may raise them only for customers of more than a month.
4. **Keys:** in both projects, create a key for Object Storage (Security, S3 credentials), and in the first an API token that may read and write. Write them to `~/.config/shortas/rehearsal.env`, which only you can read:

   ```bash
   STORAGE_ACCESS_KEY=...   # project rehearsal
   STORAGE_SECRET_KEY=...
   HCLOUD_TOKEN=...
   BACKUPS_ACCESS_KEY=...   # project rehearsal-backups
   BACKUPS_SECRET_KEY=...
   REGISTRY_USERNAME=...    # account of the token on GitHub
   REGISTRY_TOKEN=...
   ```

## Steps

```bash
cd infra/hetzner-cluster
rehearsal/rehearse.sh prepare        # costs nothing
rehearsal/rehearse.sh rent cpx42     # from here on it costs money
rehearsal/rehearse.sh install
rehearsal/rehearse.sh check
rehearsal/rehearse.sh backups
rehearsal/rehearse.sh grow
rehearsal/rehearse.sh check
rehearsal/rehearse.sh lose two
rehearsal/rehearse.sh lose one
rehearsal/rehearse.sh destroy
```

Each step can be repeated after a failure. Only `grow` needs `AGAIN=1` then.

**Another location:** change `hel1`, and `fsn1` if the servers go there, at the top of `rehearse.sh` and in `environments/rehearsal/`. The two must differ.

**To look around:** `ssh -i ~/.config/shortas/rehearsal/ssh root@<address>`, with the address from `environments/rehearsal/servers.tfvars.json`. The names `*.rehearsal.test` exist nowhere, and emails go to a stand-in, so nobody outside gets any.

`install` also shows a key with which the server could read the repository. Ignore it: only releases need that.

## What has to come out

| Step | Right |
|---|---|
| `install` | "seen" shows the public addresses of the load balancers. If not, correct "A server" in [the README](../README.md#a-server) |
| `check` | The click has your own address. Only port 22 is open |
| `backups` | Nothing is `MISSING`, and as many links are restored as there were |
| `grow` | No failed links, and as many clicks stored as links answered |
| `lose` | About a third of the visits fail for 30 to 40 seconds. After that, single ones may fail or take 3 seconds for up to 2 minutes. The rest works within 10 minutes. Alerts: `ServerDown`, `LoadBalancerMissesServer` and `DatabaseCopyMissing`. A few clicks may be missing |
| `destroy` | "Nothing is left" |

**Not part of it:** certificates of Let's Encrypt, the customers' domains and the mail server need real names, mirrored disks need a dedicated server, and how much the servers can take says nothing with this size. All of that is for [stage 1](../../../openspec/changes/hetzner-cluster/tasks.md).

## Results

| Date | Servers | Connect from | Grow | Lose | Hours, cost |
|---|---|---|---|---|---|
| | | | | | |
