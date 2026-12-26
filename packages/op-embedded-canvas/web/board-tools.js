// Pure canonical .op document helpers for artboard discovery, image replacement,
// and text updates applied back through PortableCanvas::apply_shared.

export function getDocumentPages(doc) {
  if (!doc || typeof doc !== 'object') return [];
  if (Array.isArray(doc.pages) && doc.pages.length > 0) {
    return doc.pages.map((page, pageIndex) => ({
      pageIndex,
      id: page.id || `page_${pageIndex}`,
      name: page.name || `Page ${pageIndex + 1}`,
      children: Array.isArray(page.children) ? page.children : [],
    }));
  }
  return [
    {
      pageIndex: 0,
      id: 'root',
      name: 'Page 1',
      children: Array.isArray(doc.children) ? doc.children : [],
    },
  ];
}

export function listBoards(doc) {
  const boards = [];
  for (const page of getDocumentPages(doc)) {
    for (const node of page.children) {
      if (!node || typeof node !== 'object' || !node.id) continue;
      boards.push({
        pageIndex: page.pageIndex,
        id: String(node.id),
        name: String(node.name || node.id),
        type: String(node.type || 'frame'),
        width: Number(node.width || 0),
        height: Number(node.height || 0),
      });
    }
  }
  return boards;
}

export function findBoardInDoc(doc, idOrName) {
  const target = String(idOrName || '').trim();
  if (!target) return null;
  for (const page of getDocumentPages(doc)) {
    for (const node of page.children) {
      if (!node || typeof node !== 'object') continue;
      if (String(node.id) === target || String(node.name || '') === idOrName) {
        return { pageIndex: page.pageIndex, node };
      }
    }
  }
  for (const page of getDocumentPages(doc)) {
    for (const node of page.children) {
      if (!node || typeof node !== 'object') continue;
      if (String(node.name || '').trim() === target) {
        return { pageIndex: page.pageIndex, node };
      }
    }
  }
  return null;
}

function isReplaceHint(name) {
  const label = String(name || '');
  return label.includes('换图') || label.includes('底图') || /photo|image|cover/i.test(label);
}

export function collectEditableLayers(boardNode, docImages = {}) {
  const images = [];
  const texts = [];
  if (!boardNode || typeof boardNode !== 'object') return { images, texts };

  const resolvePreview = (src) => {
    if (typeof src !== 'string') return '';
    if (src.startsWith('data:')) return src;
    if (src.startsWith('op-image:')) {
      const key = src.slice('op-image:'.length);
      return typeof docImages?.[key] === 'string' ? docImages[key] : '';
    }
    return src;
  };

  const walk = (node) => {
    if (!node || typeof node !== 'object') return;
    const id = String(node.id || '');
    const name = String(node.name || id);
    if (node.type === 'image') {
      images.push({
        id,
        name,
        kind: 'image',
        src: String(node.src || ''),
        previewUrl: resolvePreview(node.src),
        priority: isReplaceHint(name) ? 0 : 1,
      });
    } else if (Array.isArray(node.fills)) {
      node.fills.forEach((fill, fillIndex) => {
        if (fill && fill.type === 'image') {
          const rawUrl = fill.url || fill.src || '';
          images.push({
            id,
            name,
            kind: 'imageFill',
            fillIndex,
            src: String(rawUrl),
            previewUrl: resolvePreview(rawUrl),
            priority: isReplaceHint(name) ? 0 : 1,
          });
        }
      });
    }
    if (node.type === 'text') {
      texts.push({
        id,
        name,
        content: String(node.content ?? ''),
        fontSize: Number(node.fontSize || 16),
      });
    }
    if (Array.isArray(node.children)) {
      for (const child of node.children) walk(child);
    }
  };

  walk(boardNode);
  images.sort((a, b) => a.priority - b.priority);
  texts.sort((a, b) => b.fontSize - a.fontSize);
  return { images, texts };
}

function findNodeMut(nodes, targetId) {
  for (const node of nodes || []) {
    if (!node || typeof node !== 'object') continue;
    if (String(node.id) === targetId) return node;
    if (Array.isArray(node.children)) {
      const found = findNodeMut(node.children, targetId);
      if (found) return found;
    }
  }
  return null;
}

function findNodeAcrossDoc(doc, nodeId) {
  if (Array.isArray(doc.pages)) {
    for (const page of doc.pages) {
      const found = findNodeMut(page.children, nodeId);
      if (found) return found;
    }
    return null;
  }
  return findNodeMut(doc.children, nodeId);
}

export function replaceLayerImageInDoc(doc, nodeId, dataUrl, fillIndex = null) {
  if (typeof dataUrl !== 'string' || !dataUrl.startsWith('data:image/')) {
    throw new Error('仅支持 PNG / JPEG / WebP / GIF 图片');
  }
  const node = findNodeAcrossDoc(doc, String(nodeId));
  if (!node) throw new Error('未找到目标图片图层');

  if (!doc.images || typeof doc.images !== 'object') {
    doc.images = {};
  }
  const key = 'webimg_' + Date.now().toString(36) + '_' + Math.random().toString(36).slice(2, 8);
  doc.images[key] = dataUrl;
  const ref = 'op-image:' + key;

  if (node.type === 'image') {
    node.src = ref;
  } else if (Array.isArray(node.fills)) {
    const idx =
      typeof fillIndex === 'number'
        ? fillIndex
        : node.fills.findIndex((f) => f && f.type === 'image');
    if (idx < 0 || !node.fills[idx]) throw new Error('该图层不包含可替换的图片填充');
    if ('url' in node.fills[idx] || !('src' in node.fills[idx])) {
      node.fills[idx].url = ref;
    } else {
      node.fills[idx].src = ref;
    }
  } else {
    throw new Error('选中的图层不是图片图层');
  }
  return { key, ref, nodeName: String(node.name || node.id) };
}

export function updateLayerTextInDoc(doc, nodeId, updates) {
  const node = findNodeAcrossDoc(doc, String(nodeId));
  if (!node || node.type !== 'text') throw new Error('未找到目标文字图层');
  if (typeof updates.content === 'string') {
    node.content = updates.content;
  }
  if (typeof updates.fontSize === 'number' && Number.isFinite(updates.fontSize)) {
    const clamped = Math.max(8, Math.min(600, Math.round(updates.fontSize)));
    node.fontSize = clamped;
  }
  return { nodeName: String(node.name || node.id), content: node.content, fontSize: node.fontSize };
}

export function createBlankCopyDocument(title = '未命名海报') {
  return {
    version: '2.8',
    name: title,
    pages: [
      {
        id: 'page-1',
        name: 'Page 1',
        children: [
          {
            id: 'board-1',
            type: 'frame',
            name: '01 空白画板',
            x: 0,
            y: 0,
            width: 1080,
            height: 1440,
            clip: true,
            fills: [{ type: 'solid', color: '#f7f5f0' }],
            children: [
              {
                id: 'title-1',
                type: 'text',
                name: '主标题',
                x: 96,
                y: 160,
                width: 888,
                content: '在这里开始你的设计',
                fontFamily: 'Noto Sans SC',
                fontSize: 96,
                fontWeight: 700,
                fill: '#18181b',
              },
              {
                id: 'subtitle-1',
                type: 'text',
                name: '副标题',
                x: 96,
                y: 310,
                width: 888,
                content: '双击文字直接编辑，或点击右上角「图文编辑」替换文字与图片。',
                fontFamily: 'Noto Sans SC',
                fontSize: 34,
                fontWeight: 400,
                fill: '#52525b',
              },
            ],
          },
        ],
      },
    ],
  };
}
