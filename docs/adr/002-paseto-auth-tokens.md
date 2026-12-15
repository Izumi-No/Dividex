# ADR-002: PASETO v4.local for Auth Tokens

## Status
Accepted

## Date
2026-12-13

## Context
We need a secure, modern token format for authentication and authorization. Options considered:
- JWT (RS256/HS256) — widely supported but algorithm confusion attacks, no mandatory encryption
- PASETO v4.local — symmetric authenticated encryption, versioned, no algorithm agility
- Opaque tokens (random strings) — requires server-side session store

## Decision
**PASETO v4.local (symmetric authenticated encryption)** for both access and refresh tokens.

### Token Configuration
- **Version**: v4 (latest as of 2026)
- **Purpose**: `local` (symmetric encryption)
- **Key**: 32-byte symmetric key (256-bit)
- **Key Storage**: OpenBao/Vault KV v2 at `secret/data/identity/paseto-keys`
- **Key Rotation**: Supported via `rotate_paseto_keys()` — keeps old key for verification window

### Claims Structure
```json
{
  "iss": "dividex",
  "sub": "<user_id>",
  "aud": "dividex-api",
  "jti": "<session_id>",
  "exp": "2026-12-13T15:30:00Z",
  "iat": "2026-12-13T15:15:00Z",
  "nbf": "2026-12-13T15:15:00Z",
  "type": "access" | "refresh"
}
```

### Token Lifetimes
- **Access Token**: 15 minutes (900 seconds)
- **Refresh Token**: 7 days (604,800 seconds)
- **Refresh Rotation**: On each refresh, old session revoked, new session issued

### Refresh Token Storage
- Stored as **SHA-256 hash** in database (`RefreshTokenHash` value object)
- Never stored in plaintext
- Compared via constant-time comparison

## Consequences

### Positive
- No algorithm confusion (single purpose per version)
- Encrypted by default (no plaintext claims)
- Symmetric keys simpler than JWKS infrastructure
- Rust implementation (`rusty_paseto`) is well-maintained
- Key rotation without redeploy via Vault

### Negative
- Less ecosystem tooling than JWT
- Some API gateways/proxies expect JWT
- Key management operational burden (mitigated by Vault)

## Implementation
- **Library**: `rusty_paseto` v0.10
- **Key Fetch**: `OpenBaoClient::get_paseto_keys()` at startup + rotation
- **Verification**: `paseto_keys.verify_token(token, &claims)` in auth middleware
- **Middleware**: `verify_access_token()` extracts and validates claims

## Related
- [ADR-003: OpenBao/Vault for Secret Management](./003-openbao-secret-management.md)
- `apps/backend/src/modules/identity/infrastructure/security/openbao_client.rs`
- `apps/backend/src/modules/identity/infrastructure/api/routes.rs` (auth middleware)