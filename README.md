# Shortas

A self-hostable URL shortener with custom domains, conditional routing and real-time click analytics. The backend is Rust and the dashboard is React.

```
 visitor --> Click Router --> Click Tracker --> Click Aggregator --> ClickHouse
                 ^                                                      |
                 | routes                                     analytics |
                 |                                                      v
            Click Router API <---- Management API <---- Dashboard <--- user
```

- Short links on your own domains, with automatic Let's Encrypt certificates
- Conditional routing by country, device, browser, OS or language
- Click analytics streamed into ClickHouse, visible within seconds
- QR codes, Safe Browsing checks, and team workspaces

## Quick start

```bash
git clone --recurse-submodules https://github.com/FlyingCow/shortas.git
cd shortas
cp workers/route-verifier/.env.example workers/route-verifier/.env   # set GSB_API_KEY
cp workers/cert-bot/.env.example workers/cert-bot/.env
cd infra/custom && docker compose up -d
```

Open <http://localhost:3000> and sign in as `testuser` / `testpassword`.

## Documentation

Full docs are in [`docs/`](docs/index.md). To browse them as a site, [preview them locally](docs/README.md#preview-locally):

- [Getting Started](docs/getting-started/index.md): local stack, sample data, URLs
- [Architecture](docs/architecture/index.md): how the pieces fit
- [Deployment](docs/deployment/index.md): Hetzner and AWS
- [Development](docs/development/index.md): repo layout, build, test
- [API](docs/api/index.md): Management API

## License

[MIT](LICENSE)
