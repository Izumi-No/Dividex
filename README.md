# Dividex

A modular monolith backend built with Rust, implementing Clean Architecture with domain-driven design.

## Overview

Dividex is a backend system for managing shared expenses, households, and bills. It follows a modular monolith architecture where each module is a self-contained bounded context with its own domain, application, and infrastructure layers.

## Architecture

```
apps/backend/
├── src/
│   ├── modules/
│   │   ├── identity/     # Authentication & authorization (canonical module)
│   │   ├── household/    # Household & member management
│   │   ├── billing/      # Bill management & OCR processing
│   │   └── iot/          # Device management (planned)
│   ├── config/           # Configuration management
│   ├── observability/    # OpenTelemetry, Prometheus, health checks
│   └── runtime.rs        # Application runtime setup
├── migrations/           # SQLx database migrations
└── tests/                # Unit, integration, contract, and load tests
```

## Technology Stack

| Category | Technology |
|----------|------------|
| Language | Rust 2024 Edition |
| Web Framework | Axum 0.8 |
| Database | PostgreSQL (sqlx 0.9) |
| Event Bus | Valkey/Redis Streams |
| Secret Management | OpenBao (Vault KV v2) |
| Auth Tokens | PASETO v4.local (rusty_paseto) |
| Password Hashing | Argon2 (argon2 crate) |
| Validation | Garde (input DTOs) |
| API Docs | utoipa (OpenAPI 3.1) |
| Observability | OpenTelemetry, Prometheus, Jaeger |
| Testing | testcontainers, mockall, proptest, axum-test |

## Modules

### Identity (Canonical)
- User registration with email/password
- Login with PASETO token issuance (access + refresh)
- Token refresh with rotation
- Password change
- User demotion (admin → member)
- User removal
- Session revocation

### Household
- Household CRUD
- Member management (add, remove, update weight)
- Weight-based split calculations

### Billing
- Bill CRUD with items and splits
- Bill type management
- OCR processing (Tesseract + Nemotron)
- Multiple split strategies

### IoT (Planned)
- Device registration & management
- Telemetry ingestion
- Device hierarchies

## Getting Started

### Prerequisites
- Rust 1.80+
- PostgreSQL 16+
- Valkey/Redis 9+
- OpenBao/Vault

### Development Setup
```bash
# Clone the repository
git clone https://github.com/Izumi-No/Dividex.git
cd Dividex

# Start dependencies
docker-compose up -d

# Initialize secrets
./scripts/init-secrets.sh

# Run migrations
sqlx migrate run --database-url postgres://postgres:postgres@127.0.0.1:5432/postgres

# Run the application
cargo run -p backend
```

### Running Tests
```bash
# Unit tests only (fast)
cargo test -p backend --lib

# Integration tests (requires docker)
cargo test -p backend --test mod

# All tests with features
cargo test -p backend --features full
```

### Load Testing
```bash
# Requires running services
k6 run tests/load/baseline.js -e BASE_URL=http://localhost:3000
```

## Git Workflow

This project uses **gitflow**:
- `main` - Production branch (protected, requires PR)
- `develop` - Integration branch (protected, requires PR)
- `feature/*` - Feature branches
- `release/*` - Release preparation branches
- `hotfix/*` - Emergency fixes for production

### Commit Convention
All commits must follow [Conventional Commits](https://www.conventionalcommits.org/):
```
type(scope): description

[optional body]

[optional footer]
```

Types: `feat`, `fix`, `docs`, `style`, `refactor`, `test`, `chore`, `perf`, `ci`, `build`, `revert`

Examples:
```
feat(identity): add email verification endpoint
fix(billing): handle OCR parsing error for receipts
chore(deps): update sqlx to 0.8
refactor(household)!: change member weight to Decimal
```

## Git Hooks

The project includes git hooks (in `.git/hooks/`):
- **pre-commit**: `cargo fmt --check`, `cargo clippy`, `cargo test --lib`
- **commit-msg**: Validates Conventional Commits format
- **pre-push**: `cargo build`, `cargo test --lib`

## CI/CD

GitHub Actions workflows:
- `ci.yml` - Unit tests, linting, formatting
- `integration.yml` - Integration tests with containers
- `contract.yml` - Contract/OpenAPI tests
- `build.yml` - Build release artifacts
- `load.yml` - Load testing (manual trigger)
- `audit.yml` - Security audit (cargo-audit, cargo-deny)

## Documentation

- [Architecture Decision Records](docs/adr/)
- [Clean Architecture Guide](docs/clean-architecture.md)
- [Domain Modeling Guidelines](docs/domain-modeling-guidelines.md)
- [TDD Guidelines](docs/tdd-guidelines.md)
- [Billing Domain Design](docs/billing-domain-design.md)

## License

MIT License - see [LICENSE](LICENSE) for details.
