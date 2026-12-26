// IndexedDB persistence for independent OP Studio Web local copies.
// Copies remain local to the user's browser; originals are never overwritten
// and nothing is auto-uploaded to the community.

const DB_NAME = 'op-studio-web-copies';
const DB_VERSION = 1;
const STORE_NAME = 'copies';

let memoryFallback = new Map();
let dbPromise = null;

function openDb() {
  if (dbPromise) return dbPromise;
  if (typeof indexedDB === 'undefined') {
    return Promise.resolve(null);
  }
  dbPromise = new Promise((resolve) => {
    try {
      const req = indexedDB.open(DB_NAME, DB_VERSION);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(STORE_NAME)) {
          const store = db.createObjectStore(STORE_NAME, { keyPath: 'id' });
          store.createIndex('updatedAt', 'updatedAt', { unique: false });
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
  return dbPromise;
}

function runTx(db, mode, operation) {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, mode);
    const store = tx.objectStore(STORE_NAME);
    const req = operation(store);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error || new Error('IndexedDB request failed'));
  });
}

export function createCopyId() {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return 'copy_' + crypto.randomUUID().replace(/-/g, '').slice(0, 16);
  }
  return 'copy_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
}

export async function putCopy(record) {
  const now = new Date().toISOString();
  const entry = {
    ...record,
    id: record.id || createCopyId(),
    createdAt: record.createdAt || now,
    updatedAt: now,
  };
  const db = await openDb();
  if (!db) {
    memoryFallback.set(entry.id, entry);
    return entry;
  }
  await runTx(db, 'readwrite', (store) => store.put(entry));
  return entry;
}

export async function getCopy(id) {
  if (!id) return null;
  const db = await openDb();
  if (!db) {
    return memoryFallback.get(id) || null;
  }
  const result = await runTx(db, 'readonly', (store) => store.get(id));
  return result || null;
}

export async function listCopies() {
  const db = await openDb();
  if (!db) {
    return Array.from(memoryFallback.values()).sort((a, b) =>
      String(b.updatedAt || '').localeCompare(String(a.updatedAt || '')),
    );
  }
  const all = (await runTx(db, 'readonly', (store) => store.getAll())) || [];
  return all.sort((a, b) => String(b.updatedAt || '').localeCompare(String(a.updatedAt || '')));
}

export async function deleteCopy(id) {
  if (!id) return;
  const db = await openDb();
  if (!db) {
    memoryFallback.delete(id);
    return;
  }
  await runTx(db, 'readwrite', (store) => store.delete(id));
}
