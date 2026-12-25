# Shortas

Short links on your own domains, with rules for where each visitor goes and statistics within seconds. The backend is written in Rust, the web apps in React, and you can run all of it yourself.

[![Shortas at a glance: the click path from Click Router over two event streams to ClickHouse, and the management path from the dashboard to the databases both use](docs/images/overview.svg)](docs/images/overview.svg)

- **Your own domains,** with certificates from Let's Encrypt
- **Rules** by country, language, device, browser and operating system
- **Statistics** of clicks and conversions
- **QR codes,** checks for unsafe destinations, and workspaces for teams
- **AI assistants** such as Claude can manage links

## Start

You need Docker and about 10 GB of free memory:

```bash
git clone --recurse-submodules https://github.com/shortas-tech/shortas.git
cd shortas
cp workers/route-verifier/.env.example workers/route-verifier/.env
cp workers/cert-bot/.env.example workers/cert-bot/.env
cd infra/custom && docker compose up -d
```

Then open <http://localhost:3000> and sign in as `testuser` with the password `testpassword`. [Local setup](docs/develop/setup.md) has sample data and all addresses.

## Documentation

- [Architecture](docs/develop/architecture.md): how it works
- [Contributing](docs/develop/contributing.md): change, build and test it
- [Deployment](docs/operate/deployment.md): run it on Hetzner or AWS
- [All pages](docs/README.md)

## License

[MIT](LICENSE)
