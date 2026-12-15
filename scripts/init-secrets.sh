#!/bin/bash
set -e

VAULT_ADDR="http://127.0.0.1:8200"
VAULT_TOKEN="root"

echo "Waiting for OpenBao to be ready..."
until curl -sf -H "X-Vault-Token: $VAULT_TOKEN" "$VAULT_ADDR/v1/sys/health" | grep -q '"initialized":true'; do
    sleep 1
done

echo "OpenBao is ready. Creating PASETO keys..."

# Enable KV v2 secrets engine at 'secret' path
curl -sf -H "X-Vault-Token: $VAULT_TOKEN" \
    -X POST \
    -d '{"type":"kv-v2"}' \
    "$VAULT_ADDR/v1/sys/mounts/secret" > /dev/null 2>&1 || echo "KV v2 already enabled"

# Generate a random 32-byte key and store it base64 encoded
KEY=$(openssl rand -base64 32)
CREATED_AT=$(date -u +"%Y-%m-%dT%H:%M:%SZ")

# Store the secret
curl -sf -H "X-Vault-Token: $VAULT_TOKEN" \
    -X POST \
    -d "{\"data\":{\"key\":\"$KEY\",\"created_at\":\"$CREATED_AT\",\"version\":1}}" \
    "$VAULT_ADDR/v1/secret/data/identity/paseto-keys" > /dev/null

echo "PASETO keys created successfully!"
echo "Key: $KEY"
echo "Created at: $CREATED_AT"