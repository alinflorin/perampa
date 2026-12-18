-- perampa initial schema. All ids are UUIDs, all timestamps are UTC, all deletes are soft (deleted_at).
CREATE EXTENSION IF NOT EXISTS unaccent;

CREATE TABLE services (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name          text NOT NULL,
    legal_name    text,
    cui           text,
    reg_no        text,
    address       text,
    phone         text,
    email         text,
    terms         text,
    vat_enabled   boolean NOT NULL DEFAULT true,
    vat_rate      numeric(5,2) NOT NULL DEFAULT 21,
    currency      text NOT NULL DEFAULT 'RON',
    language      text NOT NULL DEFAULT 'ro' CHECK (language IN ('ro', 'en')),
    quote_prefix  text NOT NULL DEFAULT 'DEV',
    -- Last used quote number; the next quote gets quote_counter + 1. Never decreases, so numbers are never reused.
    quote_counter bigint NOT NULL DEFAULT 0,
    owner_email   text NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    deleted_at    timestamptz
);
CREATE INDEX services_owner_idx ON services (owner_email) WHERE deleted_at IS NULL;

-- Membership is keyed by email and resolved on every request; no invitation status.
CREATE TABLE service_members (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    service_id uuid NOT NULL REFERENCES services (id),
    email      text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz
);
CREATE UNIQUE INDEX service_members_active_uq ON service_members (service_id, email) WHERE deleted_at IS NULL;
CREATE INDEX service_members_email_idx ON service_members (email) WHERE deleted_at IS NULL;

CREATE TABLE user_settings (
    email              text PRIMARY KEY,
    default_service_id uuid REFERENCES services (id),
    updated_at         timestamptz NOT NULL DEFAULT now()
);

-- Stamp and logo: separate one-to-one tables so normal service queries never load image bytes. Encrypted PNG (AES-GCM).
CREATE TABLE service_stamps (
    service_id uuid PRIMARY KEY REFERENCES services (id),
    image_enc  bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz
);
CREATE TABLE service_logos (
    service_id uuid PRIMARY KEY REFERENCES services (id),
    image_enc  bytea NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz
);

CREATE TABLE customers (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    service_id uuid NOT NULL REFERENCES services (id),
    kind       text NOT NULL CHECK (kind IN ('individual', 'company')),
    name       text NOT NULL,
    cnp_enc    bytea,
    cui        text,
    reg_no     text,
    address    text,
    phone      text,
    email      text,
    created_by text NOT NULL,
    updated_by text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    deleted_at timestamptz
);
CREATE INDEX customers_service_idx ON customers (service_id) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX customers_cui_uq ON customers (service_id, upper(cui)) WHERE deleted_at IS NULL AND cui IS NOT NULL;

CREATE TABLE cars (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    customer_id uuid NOT NULL REFERENCES customers (id),
    vin         text NOT NULL,
    plate       text NOT NULL,
    make        text NOT NULL,
    model       text NOT NULL,
    year        integer NOT NULL CHECK (year BETWEEN 1900 AND 2100),
    created_by  text NOT NULL,
    updated_by  text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    deleted_at  timestamptz
);
CREATE INDEX cars_customer_idx ON cars (customer_id) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX cars_vin_uq ON cars (customer_id, vin) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX cars_plate_uq ON cars (customer_id, plate) WHERE deleted_at IS NULL;

CREATE TABLE quotes (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    service_id     uuid NOT NULL REFERENCES services (id),
    customer_id    uuid NOT NULL REFERENCES customers (id),
    car_id         uuid NOT NULL REFERENCES cars (id),
    number         bigint NOT NULL,
    name           text NOT NULL,
    odometer_km    integer NOT NULL CHECK (odometer_km >= 0),
    notes          text,
    discount_kind  text CHECK (discount_kind IN ('percent', 'fixed')),
    discount_value numeric(14,4),
    created_by     text NOT NULL,
    updated_by     text NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    deleted_at     timestamptz,
    UNIQUE (service_id, number)
);
CREATE INDEX quotes_service_idx ON quotes (service_id, number DESC) WHERE deleted_at IS NULL;

-- Prices are stored WITHOUT VAT.
CREATE TABLE quote_lines (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    quote_id       uuid NOT NULL REFERENCES quotes (id),
    position       integer NOT NULL,
    kind           text NOT NULL CHECK (kind IN ('part', 'labour')),
    description    text NOT NULL,
    unit           text NOT NULL,
    quantity       numeric(14,4) NOT NULL CHECK (quantity > 0),
    unit_price     numeric(14,4) NOT NULL CHECK (unit_price >= 0),
    discount_kind  text CHECK (discount_kind IN ('percent', 'fixed')),
    discount_value numeric(14,4),
    created_at     timestamptz NOT NULL DEFAULT now(),
    deleted_at     timestamptz
);
CREATE INDEX quote_lines_quote_idx ON quote_lines (quote_id, position) WHERE deleted_at IS NULL;

CREATE TABLE catalog_items (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    service_id    uuid NOT NULL REFERENCES services (id),
    kind          text NOT NULL CHECK (kind IN ('part', 'labour')),
    name          text NOT NULL,
    unit          text NOT NULL,
    default_price numeric(14,4) NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    deleted_at    timestamptz
);
CREATE UNIQUE INDEX catalog_items_name_uq ON catalog_items (service_id, lower(name)) WHERE deleted_at IS NULL;

-- Frozen, independent copy of a quote for the customer share link (encrypted JSON). Survives deletion of the quote and the service.
CREATE TABLE share_snapshots (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    payload_enc bytea NOT NULL,
    created_by  text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    deleted_at  timestamptz
);
