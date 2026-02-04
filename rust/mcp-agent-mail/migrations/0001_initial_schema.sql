-- Enable foreign key support
PRAGMA foreign_keys = ON;

-- Projects
CREATE TABLE IF NOT EXISTS projects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug VARCHAR(255) NOT NULL UNIQUE,
    human_key VARCHAR(255) NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_projects_slug ON projects(slug);
CREATE INDEX IF NOT EXISTS idx_projects_human_key ON projects(human_key);

-- Products
CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_uid VARCHAR(64) NOT NULL UNIQUE,
    name VARCHAR(255) NOT NULL UNIQUE,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_products_product_uid ON products(product_uid);
CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);

-- ProductProjectLink
CREATE TABLE IF NOT EXISTS product_project_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    product_id INTEGER NOT NULL,
    project_id INTEGER NOT NULL,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE CASCADE,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
    UNIQUE(product_id, project_id)
);
CREATE INDEX IF NOT EXISTS idx_product_project_links_product_project ON product_project_links(product_id, project_id);

-- Agents
CREATE TABLE IF NOT EXISTS agents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    name VARCHAR(128) NOT NULL,
    program VARCHAR(128) NOT NULL,
    model VARCHAR(128) NOT NULL,
    task_description VARCHAR(2048) DEFAULT '',
    inception_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    last_active_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    attachments_policy VARCHAR(16) DEFAULT 'auto',
    contact_policy VARCHAR(16) DEFAULT 'auto',
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
    UNIQUE(project_id, name)
);
CREATE INDEX IF NOT EXISTS idx_agents_project_name ON agents(project_id, name);

-- Messages
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    sender_id INTEGER NOT NULL,
    thread_id VARCHAR(128),
    subject VARCHAR(512) NOT NULL,
    body_md TEXT NOT NULL,
    importance VARCHAR(16) DEFAULT 'normal',
    ack_required BOOLEAN DEFAULT 0,
    created_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    attachments JSON NOT NULL DEFAULT '[]',
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (sender_id) REFERENCES agents(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_messages_thread_id ON messages(thread_id);
CREATE INDEX IF NOT EXISTS idx_messages_project_created ON messages(project_id, created_ts);
CREATE INDEX IF NOT EXISTS idx_messages_project_sender_created ON messages(project_id, sender_id, created_ts);
CREATE INDEX IF NOT EXISTS idx_messages_created_ts ON messages(created_ts);
CREATE INDEX IF NOT EXISTS idx_messages_importance ON messages(importance);

-- MessageRecipient
CREATE TABLE IF NOT EXISTS message_recipients (
    message_id INTEGER NOT NULL,
    agent_id INTEGER NOT NULL,
    kind VARCHAR(8) DEFAULT 'to',
    read_ts TIMESTAMP,
    ack_ts TIMESTAMP,
    PRIMARY KEY (message_id, agent_id),
    FOREIGN KEY (message_id) REFERENCES messages(id) ON DELETE CASCADE,
    FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_message_recipients_agent_message ON message_recipients(agent_id, message_id);
CREATE INDEX IF NOT EXISTS idx_message_recipients_agent ON message_recipients(agent_id);

-- FileReservation
CREATE TABLE IF NOT EXISTS file_reservations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    agent_id INTEGER NOT NULL,
    path_pattern VARCHAR(512) NOT NULL,
    exclusive BOOLEAN DEFAULT 1,
    reason VARCHAR(512) DEFAULT '',
    created_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_ts TIMESTAMP NOT NULL,
    released_ts TIMESTAMP,
    FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_file_reservations_project_released_expires ON file_reservations(project_id, released_ts, expires_ts);
CREATE INDEX IF NOT EXISTS idx_file_reservations_project_agent_released ON file_reservations(project_id, agent_id, released_ts);
CREATE INDEX IF NOT EXISTS idx_file_reservations_expires_ts ON file_reservations(expires_ts);

-- AgentLink
CREATE TABLE IF NOT EXISTS agent_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    a_project_id INTEGER NOT NULL,
    a_agent_id INTEGER NOT NULL,
    b_project_id INTEGER NOT NULL,
    b_agent_id INTEGER NOT NULL,
    status VARCHAR(16) DEFAULT 'pending',
    reason VARCHAR(512) DEFAULT '',
    created_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_ts TIMESTAMP,
    FOREIGN KEY (a_project_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (a_agent_id) REFERENCES agents(id) ON DELETE CASCADE,
    FOREIGN KEY (b_project_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (b_agent_id) REFERENCES agents(id) ON DELETE CASCADE,
    UNIQUE(a_project_id, a_agent_id, b_project_id, b_agent_id)
);
CREATE INDEX IF NOT EXISTS idx_agent_links_a_project ON agent_links(a_project_id);
CREATE INDEX IF NOT EXISTS idx_agent_links_b_project ON agent_links(b_project_id);
CREATE INDEX IF NOT EXISTS idx_agent_links_b_project_agent ON agent_links(b_project_id, b_agent_id);
CREATE INDEX IF NOT EXISTS idx_agent_links_status ON agent_links(status);

-- ProjectSiblingSuggestion
CREATE TABLE IF NOT EXISTS project_sibling_suggestions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_a_id INTEGER NOT NULL,
    project_b_id INTEGER NOT NULL,
    score FLOAT DEFAULT 0.0,
    status VARCHAR(16) DEFAULT 'suggested',
    rationale VARCHAR(4096) DEFAULT '',
    created_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    evaluated_ts TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    confirmed_ts TIMESTAMP,
    dismissed_ts TIMESTAMP,
    FOREIGN KEY (project_a_id) REFERENCES projects(id) ON DELETE CASCADE,
    FOREIGN KEY (project_b_id) REFERENCES projects(id) ON DELETE CASCADE,
    UNIQUE(project_a_id, project_b_id)
);

-- FTS5
CREATE VIRTUAL TABLE IF NOT EXISTS fts_messages USING fts5(message_id UNINDEXED, subject, body);

CREATE TRIGGER IF NOT EXISTS fts_messages_ai
AFTER INSERT ON messages
BEGIN
    INSERT INTO fts_messages(rowid, message_id, subject, body)
    VALUES (new.id, new.id, new.subject, new.body_md);
END;

CREATE TRIGGER IF NOT EXISTS fts_messages_ad
AFTER DELETE ON messages
BEGIN
    DELETE FROM fts_messages WHERE rowid = old.id;
END;

CREATE TRIGGER IF NOT EXISTS fts_messages_au
AFTER UPDATE ON messages
BEGIN
    DELETE FROM fts_messages WHERE rowid = old.id;
    INSERT INTO fts_messages(rowid, message_id, subject, body)
    VALUES (new.id, new.id, new.subject, new.body_md);
END;
