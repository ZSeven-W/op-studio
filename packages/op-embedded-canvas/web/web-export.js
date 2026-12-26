// Client-side SVG, PNG, and .op export helpers backed by PortableCanvas::export_svg.

const MAX_RASTER_EDGE = 4096;

function escapeXmlAttr(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('"', '&quot;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;');
}

export function resolveInlineOpImages(svgText, documentJson) {
  if (!svgText || !svgText.includes('op-image:')) return svgText;
  let images = null;
  try {
    const doc = typeof documentJson === 'string' ? JSON.parse(documentJson) : documentJson;
    images = doc && typeof doc.images === 'object' ? doc.images : null;
  } catch {
    return svgText;
  }
  if (!images) return svgText;
  return svgText.replace(/op-image:([A-Za-z0-9._:-]+)/g, (match, key) => {
    const resolved = images[key];
    return typeof resolved === 'string' && resolved.startsWith('data:')
      ? escapeXmlAttr(resolved)
      : match;
  });
}

export function parseSvgDimensions(svgText) {
  const widthMatch = svgText.match(/\bwidth="([0-9.]+)(?:px)?"/i);
  const heightMatch = svgText.match(/\bheight="([0-9.]+)(?:px)?"/i);
  if (widthMatch && heightMatch) {
    const w = Math.round(Number(widthMatch[1]));
    const h = Math.round(Number(heightMatch[1]));
    if (w > 0 && h > 0) return { width: w, height: h };
  }
  const vbMatch = svgText.match(/\bviewBox="[^"]*?\s+([0-9.]+)\s+([0-9.]+)"/i);
  if (vbMatch) {
    const w = Math.round(Number(vbMatch[1]));
    const h = Math.round(Number(vbMatch[2]));
    if (w > 0 && h > 0) return { width: w, height: h };
  }
  return { width: 1080, height: 1440 };
}

export function exportBoardSvg(editor, documentJson, boardId) {
  const raw = editor.export_svg(boardId || null);
  return resolveInlineOpImages(raw, documentJson);
}

export async function rasterizeSvgToPngBlob(svgText, requestedScale = 1) {
  const { width, height } = parseSvgDimensions(svgText);
  const maxDim = Math.max(width, height, 1);
  const scale = Math.min(requestedScale, MAX_RASTER_EDGE / maxDim);
  const outWidth = Math.max(1, Math.round(width * scale));
  const outHeight = Math.max(1, Math.round(height * scale));

  const svgBlob = new Blob([svgText], { type: 'image/svg+xml;charset=utf-8' });
  const svgUrl = URL.createObjectURL(svgBlob);
  try {
    const img = await new Promise((resolve, reject) => {
      const image = new Image();
      image.decoding = 'async';
      image.onload = () => resolve(image);
      image.onerror = () => reject(new Error('无法将当前画板 SVG 渲染为图片'));
      image.src = svgUrl;
    });
    const canvas = document.createElement('canvas');
    canvas.width = outWidth;
    canvas.height = outHeight;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('浏览器不支持 2D 导出画布');
    ctx.drawImage(img, 0, 0, outWidth, outHeight);
    const blob = await new Promise((resolve, reject) => {
      canvas.toBlob(
        (result) => (result ? resolve(result) : reject(new Error('PNG 编码失败'))),
        'image/png',
      );
    });
    return { blob, width: outWidth, height: outHeight };
  } finally {
    URL.revokeObjectURL(svgUrl);
  }
}

export function sanitizeDownloadName(name, extension) {
  const base = String(name || 'op-studio-export')
    .replace(/[\\/:*?"<>|\p{Cc}]/gu, '-')
    .replace(/\s+/g, '-')
    .replace(/-+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 80);
  const ext = extension.startsWith('.') ? extension : '.' + extension;
  return (base || 'op-studio-export') + ext;
}

export function triggerBlobDownload(blob, filename) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}
