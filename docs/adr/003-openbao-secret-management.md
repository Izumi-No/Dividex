# ADR-003: OpenBao/Vault for Secret Management

## Status
Accepted

## Date
2026-12-13

## Context
We need centralized secret management for:
- PASETO symmetric keys (rotation without redeploy)
- Database passwords
- External API keys (OCR, email, etc.)
- TLS certificates

Options:
- Environment variables — no rotation, no audit, no versioning
- `.env` files — local only, not production-safe
- HashiCorp Vault — enterprise, complex
- **OpenBao** — open-source Vault fork, API-compatible, active community

## Decision
**OpenBao** (Vault-compatible) running in **dev mode** for development, with **KV v2 secrets engine** at `secret/identity/paseto-keys`.

### Configuration
- **Address**: `http://127.0.0.1:8200` (dev) / configurable via `VAULT_ADDR`
- **Auth**: Token auth (`root` in dev, AppRole in prod)
- **Mount**: `secret/` (KV v2)
- **Path**: `identity/paseto-keys`
- **Key Format**: Base64-encoded 32-byte key

### Key Rotation
```bash
# Generate new key
openssl rand -base64 32

# Write to Vault (versioned)
vault kv put secret/identity/paseto-keys key=<base64_key>

# App fetches on startup + periodic rotation check
```

### Client Implementation
```rust
// infrastructure/vault/openbao_client.rs
pub struct OpenBaoClient {
    client: reqwest::Client,
    address: String,
    token: String,
    mount: String,
    path: String,
}

impl OpenBaoClient {
    pub async fn get_paseto_keys(&self) -> Result<Vec<PasetoKey>, VaultError> { ... }
    pub async fn rotate_paseto_keys(&self) -> Result<(), VaultError> { ... }
}
```

## Consequences

### Positive
- Centralized secret management with audit logs
- Key rotation without application restart
- Versioned secrets (rollback capability)
- Lease/TTL support for dynamic secrets
- API-compatible with Vault (ecosystem tools work)

### Negative
- Additional infrastructure component
- Dev mode not suitable for production (unsealed, in-memory)
- Operational complexity (unsealing, backup, HA)

## Implementation
- **Dev Mode**: `docker-compose.yml` runs OpenBao with `BAO_DEV_ROOT_TOKEN_ID=root`
- **Init Script**: `scripts/init-secrets.sh` generates and stores initial PASETO key
- **Feature Flag**: `config` feature enables `config` crate for Vault settings
- **Client**: `OpenBaoClient` implements `VaultClient` port (trait in application)

## Related
- [ADR-002: PASETO v4.local for Auth Tokens](./002-paseto-auth-tokens.md)
- `scripts/init-secrets.sh`
- `apps/backend/config/*.yaml` (vault configuration)