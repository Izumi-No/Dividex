-- Add module column to outbox table for multi-module support
ALTER TABLE outbox ADD COLUMN IF NOT EXISTS module VARCHAR(50) NOT NULL DEFAULT 'identity';

-- Create index for module-based queries
CREATE INDEX IF NOT EXISTS idx_outbox_module ON outbox(module);
CREATE INDEX IF NOT EXISTS idx_outbox_module_unpublished ON outbox(module, published_at) WHERE published_at IS NULL;