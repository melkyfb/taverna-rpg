CREATE TABLE IF NOT EXISTS campaigns(
 id uuid PRIMARY KEY, owner uuid NOT NULL, version bigint NOT NULL DEFAULT 1,
 ruleset text NOT NULL DEFAULT 'demo-1');
CREATE TABLE IF NOT EXISTS rooms(c uuid REFERENCES campaigns, id uuid, PRIMARY KEY(c,id));
CREATE TABLE IF NOT EXISTS actors(c uuid, id uuid, room uuid NOT NULL,
 PRIMARY KEY(c,id), FOREIGN KEY(c,room) REFERENCES rooms);
CREATE TABLE IF NOT EXISTS items(c uuid REFERENCES campaigns, id uuid, PRIMARY KEY(c,id));
CREATE TABLE IF NOT EXISTS custody(c uuid, item uuid, room uuid, actor uuid,
 PRIMARY KEY(c,item), FOREIGN KEY(c,item) REFERENCES items,
 FOREIGN KEY(c,room) REFERENCES rooms, FOREIGN KEY(c,actor) REFERENCES actors,
 CHECK(num_nonnulls(room,actor)=1));
CREATE TABLE IF NOT EXISTS requests(c uuid REFERENCES campaigns, id uuid, item uuid NOT NULL,
 expected bigint NOT NULL, fingerprint bytea NOT NULL, status text DEFAULT 'pending' NOT NULL,
 token bigint NOT NULL DEFAULT 0, lease timestamptz NOT NULL DEFAULT '-infinity',
 PRIMARY KEY(c,id), FOREIGN KEY(c,item) REFERENCES items);
CREATE INDEX IF NOT EXISTS pending ON requests(lease) WHERE status='pending';
CREATE TABLE IF NOT EXISTS events(c uuid REFERENCES campaigns, seq bigint,
 request_id uuid, kind text NOT NULL, payload jsonb NOT NULL, schema_version int DEFAULT 1,
 PRIMARY KEY(c,seq), UNIQUE(c,request_id), FOREIGN KEY(c,request_id) REFERENCES requests);
CREATE OR REPLACE FUNCTION protect_history() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN RAISE EXCEPTION 'append only'; END $$;
CREATE OR REPLACE TRIGGER protect_history BEFORE UPDATE OR DELETE ON events
 FOR EACH STATEMENT EXECUTE FUNCTION protect_history();
