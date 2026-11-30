-- Provider observations are separate from user inventory policy. Discovery can
-- withdraw and restore an offering without changing an administrative disable.
ALTER TABLE tenant_models
    ADD COLUMN catalog_connection_id uuid,
    ADD COLUMN catalog_available boolean NOT NULL DEFAULT true,
    ADD COLUMN catalog_metadata jsonb NOT NULL DEFAULT '{}'::jsonb;

ALTER TABLE tenant_models ADD CONSTRAINT tenant_models_catalog_metadata_object
    CHECK (jsonb_typeof(catalog_metadata) = 'object');

CREATE INDEX tenant_models_catalog_connection ON tenant_models(catalog_connection_id)
    WHERE catalog_connection_id IS NOT NULL;
