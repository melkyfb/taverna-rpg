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
BEGIN
 IF TG_OP='DELETE' AND pg_trigger_depth()=2
    AND OLD.c::text=current_setting('taverna.purging_campaign',true) THEN
   RETURN OLD;
 END IF;
 RAISE EXCEPTION 'append only';
END $$;
CREATE OR REPLACE TRIGGER protect_history BEFORE UPDATE OR DELETE ON events
 FOR EACH ROW EXECUTE FUNCTION protect_history();

-- PR #2: an old campaign remains playable without a sheet.
CREATE TABLE IF NOT EXISTS sheets(
 c uuid PRIMARY KEY, actor uuid NOT NULL, body jsonb NOT NULL,
 FOREIGN KEY(c,actor) REFERENCES actors);
CREATE TABLE IF NOT EXISTS commands(
 c uuid REFERENCES campaigns, id uuid, body jsonb NOT NULL, response jsonb NOT NULL,
 PRIMARY KEY(c,id));
CREATE TABLE IF NOT EXISTS rolls(
 c uuid REFERENCES campaigns, id uuid, plan jsonb NOT NULL, result jsonb NOT NULL,
 revealed_at timestamptz, PRIMARY KEY(c,id),
 FOREIGN KEY(c,id) REFERENCES commands DEFERRABLE INITIALLY DEFERRED);
CREATE UNIQUE INDEX IF NOT EXISTS one_open_roll ON rolls(c) WHERE revealed_at IS NULL;
ALTER TABLE events ADD COLUMN IF NOT EXISTS command_id uuid;
CREATE UNIQUE INDEX IF NOT EXISTS event_command ON events(c,command_id);

-- Legacy rows stay demonstrations. No invented location for the first actor.
ALTER TABLE actors ALTER COLUMN room DROP NOT NULL;
ALTER TABLE campaigns ADD COLUMN IF NOT EXISTS config jsonb;
ALTER TABLE campaigns ADD COLUMN IF NOT EXISTS opened timestamptz;
CREATE INDEX IF NOT EXISTS library ON campaigns(owner, opened DESC NULLS LAST, id);
CREATE TABLE IF NOT EXISTS creations(
 owner uuid, request_id uuid, body jsonb NOT NULL, campaign uuid NOT NULL UNIQUE,
 PRIMARY KEY(owner,request_id),
 FOREIGN KEY(campaign) REFERENCES campaigns(id) DEFERRABLE INITIALLY DEFERRED);

-- PR #4: no prompts, credentials, URLs or generated text.
CREATE TABLE IF NOT EXISTS ai_attempts (
    id uuid PRIMARY KEY,
    owner uuid NOT NULL,
    revision uuid NOT NULL,
    operation text NOT NULL CHECK (operation IN ('connect','generate')),
    role text NOT NULL,
    mode text NOT NULL,
    model text NOT NULL,
    status text NOT NULL DEFAULT 'running',
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires timestamptz NOT NULL,
    latency_ms bigint,
    input_tokens bigint,
    output_tokens bigint
);
CREATE INDEX IF NOT EXISTS ai_session ON ai_attempts(owner,started DESC);
CREATE INDEX IF NOT EXISTS ai_quota ON ai_attempts(started)
 WHERE operation='generate' AND mode<>'mock';
CREATE INDEX IF NOT EXISTS ai_running ON ai_attempts(expires) WHERE status='running';

CREATE TABLE IF NOT EXISTS dossiers(
 c uuid REFERENCES campaigns, mock boolean, primary key(c,mock),
 version bigint NOT NULL, input jsonb NOT NULL, destination bytea NOT NULL,
 revision uuid NOT NULL, model text NOT NULL, state text NOT NULL,
 parts jsonb NOT NULL DEFAULT '[]', failure text, repair int,
 batch uuid NOT NULL, lease uuid NOT NULL, expires timestamptz NOT NULL, serial bigint NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS dossier_requests(
 c uuid REFERENCES campaigns,id uuid,body jsonb NOT NULL,primary key(c,id)
);
CREATE TABLE IF NOT EXISTS dossier_usage(
 token uuid PRIMARY KEY,c uuid REFERENCES campaigns,step int NOT NULL,
 started timestamptz NOT NULL DEFAULT clock_timestamp(), input bigint, output bigint
);
CREATE INDEX IF NOT EXISTS dossier_day ON dossier_usage(started);
CREATE TABLE IF NOT EXISTS dossier_edits(
 c uuid,mock boolean,serial bigint,parts jsonb NOT NULL,changed timestamptz DEFAULT now(),
 PRIMARY KEY(c,mock,serial),FOREIGN KEY(c,mock) REFERENCES dossiers
);

CREATE TABLE IF NOT EXISTS scenes(
 c uuid, mock boolean, seq bigint NOT NULL, game jsonb NOT NULL,
 token uuid, expires timestamptz, revision uuid,
 PRIMARY KEY(c,mock), FOREIGN KEY(c,mock) REFERENCES dossiers
);
CREATE TABLE IF NOT EXISTS scene_requests(
 c uuid REFERENCES campaigns,id uuid, body jsonb NOT NULL,PRIMARY KEY(c,id)
);
CREATE TABLE IF NOT EXISTS scene_usage(
 token uuid PRIMARY KEY,c uuid REFERENCES campaigns,started timestamptz DEFAULT clock_timestamp(),
 input bigint,output bigint
);
CREATE INDEX IF NOT EXISTS scene_day ON scene_usage(started);

-- Memory is a projection of committed turns. Audience -1 belongs to the GM.
CREATE TABLE IF NOT EXISTS memories(
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 c uuid NOT NULL,mock boolean NOT NULL,serial bigint NOT NULL,
 audience int NOT NULL,turn int NOT NULL,slot text NOT NULL,
 author text NOT NULL,reason text NOT NULL,place text NOT NULL,body text NOT NULL,
 document tsvector GENERATED ALWAYS AS (to_tsvector('portuguese'::regconfig,body)) STORED,
 UNIQUE(c,mock,serial,audience,turn,slot),
 FOREIGN KEY(c,mock) REFERENCES scenes
);
CREATE INDEX IF NOT EXISTS memory_search ON memories USING gin(document);
CREATE TABLE IF NOT EXISTS memory_vectors(
 source bigint REFERENCES memories ON DELETE CASCADE,provider bytea,embedding real[] NOT NULL,
 PRIMARY KEY(source,provider)
);
CREATE TABLE IF NOT EXISTS embedding_usage(
 id uuid PRIMARY KEY,c uuid REFERENCES campaigns,started timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX IF NOT EXISTS embedding_day ON embedding_usage(started);
DO $$ BEGIN
 IF EXISTS(SELECT FROM pg_available_extensions WHERE name='vector' AND installed_version IS NULL) THEN
   CREATE EXTENSION IF NOT EXISTS vector;
 END IF;
EXCEPTION WHEN OTHERS THEN
 RAISE NOTICE 'Busca textual disponível sem vector';
END $$;

-- Only validated fragments and pending field names, never raw responses.
ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS fragments jsonb;
ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS retry_count integer NOT NULL DEFAULT 0;
ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS retry_at timestamptz;

ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS batch_started timestamptz;
ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS last_activity timestamptz;
ALTER TABLE dossiers ADD COLUMN IF NOT EXISTS recoverable boolean NOT NULL DEFAULT false;

-- Only deleting the parent campaign may remove its append-only history.
CREATE OR REPLACE FUNCTION purge_campaign() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 DELETE FROM memories WHERE c=OLD.id;
 DELETE FROM scenes WHERE c=OLD.id;
 DELETE FROM scene_requests WHERE c=OLD.id;
 DELETE FROM scene_usage WHERE c=OLD.id;
 DELETE FROM embedding_usage WHERE c=OLD.id;
 DELETE FROM dossier_edits WHERE c=OLD.id;
 DELETE FROM dossier_requests WHERE c=OLD.id;
 DELETE FROM dossier_usage WHERE c=OLD.id;
 DELETE FROM dossiers WHERE c=OLD.id;
 PERFORM set_config('taverna.purging_campaign',OLD.id::text,true);
 DELETE FROM events WHERE c=OLD.id;
 PERFORM set_config('taverna.purging_campaign','',true);
 DELETE FROM requests WHERE c=OLD.id;
 DELETE FROM rolls WHERE c=OLD.id;
 DELETE FROM commands WHERE c=OLD.id;
 DELETE FROM sheets WHERE c=OLD.id;
 DELETE FROM custody WHERE c=OLD.id;
 DELETE FROM items WHERE c=OLD.id;
 DELETE FROM actors WHERE c=OLD.id;
 DELETE FROM rooms WHERE c=OLD.id;
 DELETE FROM creations WHERE campaign=OLD.id;
 RETURN OLD;
END $$;
CREATE OR REPLACE TRIGGER purge_campaign BEFORE DELETE ON campaigns
 FOR EACH ROW EXECUTE FUNCTION purge_campaign();

CREATE OR REPLACE FUNCTION campaign_snapshot(m campaigns) RETURNS jsonb LANGUAGE sql STABLE AS $$
 SELECT jsonb_build_array(m.version,
   (SELECT jsonb_agg(jsonb_build_array(mock,seq) ORDER BY mock) FROM scenes WHERE c=m.id),
   (SELECT jsonb_agg(jsonb_build_array(mock,batch,serial,state) ORDER BY mock) FROM dossiers WHERE c=m.id))
$$;
