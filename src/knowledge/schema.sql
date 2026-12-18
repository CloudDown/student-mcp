BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS courses(course TEXT PRIMARY KEY, title TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS docs(
    id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
    selector TEXT UNIQUE NOT NULL, course TEXT NOT NULL, filename TEXT NOT NULL,
    section TEXT, module TEXT, stamp TEXT, digest BLOB,
    total INTEGER DEFAULT 0, indexed INTEGER DEFAULT 0
);
CREATE INDEX IF NOT EXISTS by_course ON docs(course,filename);
CREATE TABLE IF NOT EXISTS delivered(
    doc TEXT REFERENCES docs(id) ON DELETE CASCADE ON UPDATE CASCADE,
    page INTEGER NOT NULL, PRIMARY KEY(doc,page)
);
CREATE TABLE IF NOT EXISTS entries(
    id INTEGER PRIMARY KEY, doc TEXT REFERENCES docs(id) ON DELETE CASCADE,
    page INTEGER NOT NULL, body TEXT NOT NULL, topic TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT 'page', evidence TEXT, related TEXT, quote TEXT,
    UNIQUE(doc,page,topic,kind)
);
CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(
    topic,body,related,content='entries',content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS added AFTER INSERT ON entries BEGIN
    INSERT INTO search(rowid,topic,body,related) VALUES(new.id,new.topic,new.body,new.related);
END;
CREATE TRIGGER IF NOT EXISTS removed AFTER DELETE ON entries BEGIN
    INSERT INTO search(search,rowid,topic,body,related) VALUES('delete',old.id,old.topic,old.body,old.related);
END;
PRAGMA user_version=1;
COMMIT;
