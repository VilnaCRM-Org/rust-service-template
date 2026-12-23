-- The transactional outbox: one row per event, written in the transaction of the change that
-- raised it and published by `service outbox-relay`. `position` orders the rows, and
-- `(id, event_type)` is the delivery identity, so a row written twice stays one row. The relay
-- claims rows with `claim_token` and `claimed_until`; `attempts` counts the times the broker
-- refused a row. `payload` is text so that the published value is byte for byte the one that was
-- checked against the size limit when it was appended.
CREATE TABLE outbox_messages (
    position BIGINT GENERATED ALWAYS AS IDENTITY,
    id UUID NOT NULL,
    topic TEXT NOT NULL,
    record_key TEXT NOT NULL,
    event_type TEXT NOT NULL,
    payload TEXT NOT NULL,
    trace_parent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    published_at TIMESTAMPTZ,
    claim_token UUID,
    claimed_until TIMESTAMPTZ,
    attempts INTEGER NOT NULL DEFAULT 0,
    CONSTRAINT outbox_messages_pkey PRIMARY KEY (position),
    CONSTRAINT outbox_messages_delivery_key UNIQUE (id, event_type)
);

-- Both indexes hold only the unpublished rows, so they stay as small as the backlog: the first
-- gives the claim its order, the second the check that no earlier row of a key still waits.
CREATE INDEX outbox_messages_pending_idx ON outbox_messages (position) WHERE published_at IS NULL;
CREATE INDEX outbox_messages_unsent_key_idx ON outbox_messages (record_key, position) WHERE published_at IS NULL;

-- The removal of old published rows searches by the time of publication.
CREATE INDEX outbox_messages_published_idx ON outbox_messages (published_at) WHERE published_at IS NOT NULL;
