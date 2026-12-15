-- Billing tables

CREATE TABLE bill_types (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    category VARCHAR(50) NOT NULL,
    default_split_method VARCHAR(20) NOT NULL,
    recurrence_json JSONB,
    default_items_json JSONB DEFAULT '[]',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE TABLE bills (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    bill_type_id UUID REFERENCES bill_types(id),
    name VARCHAR(255) NOT NULL,
    category VARCHAR(50) NOT NULL,
    period_start DATE NOT NULL,
    period_end DATE NOT NULL,
    total_amount_cents BIGINT NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'Draft',
    split_method VARCHAR(20) NOT NULL,
    notes TEXT,
    created_by UUID NOT NULL REFERENCES members(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    confirmed_at TIMESTAMPTZ,
    settled_at TIMESTAMPTZ,
    blame_json JSONB NOT NULL
);

CREATE TABLE bill_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    description TEXT NOT NULL,
    quantity NUMERIC(10,3) NOT NULL,
    unit_price_cents BIGINT NOT NULL,
    total_price_cents BIGINT NOT NULL,
    category VARCHAR(50),
    split_method VARCHAR(20) NOT NULL,
    metadata JSONB DEFAULT '{}',
    blame_json JSONB NOT NULL
);

CREATE TABLE bill_splits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    member_id UUID NOT NULL REFERENCES members(id),
    weight_bps INTEGER NOT NULL CHECK (weight_bps >= 0 AND weight_bps <= 10000),
    amount_calculated_cents BIGINT NOT NULL,
    is_custom BOOLEAN NOT NULL DEFAULT FALSE,
    blame_json JSONB NOT NULL
);

CREATE TABLE bill_item_splits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bill_item_id UUID NOT NULL REFERENCES bill_items(id) ON DELETE CASCADE,
    member_id UUID NOT NULL REFERENCES members(id),
    weight_bps INTEGER NOT NULL CHECK (weight_bps >= 0 AND weight_bps <= 10000),
    amount_calculated_cents BIGINT NOT NULL,
    is_custom BOOLEAN NOT NULL DEFAULT FALSE
);



-- Indexes
CREATE INDEX idx_bills_household_period ON bills(household_id, period_start DESC);
CREATE INDEX idx_bills_status ON bills(status);
CREATE INDEX idx_bills_category ON bills(category);
CREATE INDEX idx_bills_bill_type ON bills(bill_type_id);
CREATE INDEX idx_bill_items_bill ON bill_items(bill_id);
CREATE INDEX idx_bill_splits_bill ON bill_splits(bill_id);
CREATE INDEX idx_bill_item_splits_item ON bill_item_splits(bill_item_id);
CREATE INDEX idx_bill_types_household ON bill_types(household_id);
CREATE INDEX idx_bill_types_category ON bill_types(category);