# Local setup

This runs all of Shortas on one machine with Docker Compose: every service, database and the monitoring.

## You need

- Docker with Compose 5. `docker compose version` shows yours. Compose 2.40 refuses the files, because they define the same network twice.
- About 10 GB of free memory. The running stack uses about 5 GB, and the first start also builds the images.
- Python 3, for the sample data
- A [Google Safe Browsing API key](https://developers.google.com/safe-browsing/v4/get-started), if you want links to be checked. Without one, everything else works.

## Start

```bash
git clone --recurse-submodules https://github.com/shortas-tech/shortas.git
cd shortas
cp workers/route-verifier/.env.example workers/route-verifier/.env
cp workers/cert-bot/.env.example workers/cert-bot/.env
cd infra/custom
docker compose up -d
```

Put your Safe Browsing key in `GSB_API_KEY` in `workers/route-verifier/.env`.

Cert Bot registers with the test service of Let's Encrypt, which doesn't accept the example address in its settings. Until you add yours to `workers/cert-bot/.env`, Cert Bot keeps restarting. Everything else works without it:

```bash
CERTBOT__ACME__ACCOUNT_EMAIL=<your email address>
```

The first start builds every image from source, so it takes a while. Some containers only prepare something, such as storage buckets, event streams, database tables and notification templates. They stop by themselves: `docker compose ps -a` shows them as `Exited (0)`.

## Sign in

Open <http://localhost:3000> and sign in as `testuser` with the password `testpassword`. This user is also an administrator, so the same sign-in works for the admin panel.

## Add sample data

After signing in once, run this from the repository's root. It creates a workspace with a few links, and 21 days of clicks so that the charts show something:

```bash
python3 infra/custom/seed-dashboard-data.py
```

`--days 60` creates more. You can run it again: it replaces the sample clicks. `--help` lists the other options.

## Addresses

| What | Address | Sign-in |
|---|---|---|
| Dashboard | <http://localhost:3000> | `testuser` / `testpassword` |
| Admin panel | <http://localhost:3003> | `testuser` / `testpassword` |
| Landing page | <http://localhost:3002> | |
| Customer guide | <http://localhost:3004> | |
| Short links | <http://localhost:5800>, <https://localhost:4433> | |
| Management API, with its Swagger UI | <http://localhost:8090/swagger-ui/> | |
| Emails that Shortas sent (MailHog) | <http://localhost:8025> | |
| Keycloak | <http://localhost:8080> | `admin` / `admin` |
| Grafana | <http://localhost:3001> | `admin` / `admin` |
| Prometheus | <http://localhost:9091> | |
| RabbitMQ | <http://localhost:15672> | `guest` / `guest` |
| Object storage console | <http://localhost:9001> | `minioadmin` / `minioadmin` |
| Mongo Express | <http://localhost:8081> | `mongoexpressuser` / `mongoexpresspass` |

| Database | Port |
|---|---|
| MongoDB | 27017 |
| PostgreSQL of the Management API | 5433 |
| ClickHouse | 8123 (HTTP) |
| Redis | 6379 |
| Elasticsearch | 9200 |

These passwords are for your machine only.

## Stop

In `infra/custom`:

```bash
docker compose down        # keeps the data
docker compose down -v     # deletes it
```

Keycloak's users are in `infra/custom/fs/` and stay either way.

To work on a service, see [Contributing](contributing.md#run-one-service-from-source).
