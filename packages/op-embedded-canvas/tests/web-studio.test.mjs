import test from 'node:test';
import assert from 'node:assert/strict';
import {
  collectEditableLayers,
  createBlankCopyDocument,
  findBoardInDoc,
  listBoards,
  replaceLayerImageInDoc,
  updateLayerTextInDoc,
} from '../web/board-tools.js';
import {
  parseSvgDimensions,
  resolveInlineOpImages,
  sanitizeDownloadName,
} from '../web/web-export.js';

function sampleTenCoversFixture() {
  return {
    version: '2.8',
    name: '小红书封面 10 款',
    images: {
      arcade01: 'data:image/png;base64,AAAA',
    },
    pages: [
      {
        id: 'p1',
        name: 'Page 1',
        children: [
          {
            id: 'n1',
            type: 'frame',
            name: '01 周末画报 · 个人 IP 书单',
            width: 1080,
            height: 1440,
            children: [],
          },
          {
            id: 'n955',
            type: 'frame',
            name: '10 荧光票根 · 周末街机',
            width: 1080,
            height: 1440,
            children: [
              { id: 'n1054', type: 'image', name: '换图｜街机厅', src: 'op-image:arcade01' },
              {
                id: 'n1061',
                type: 'text',
                name: '主标题第一行',
                content: '周末去玩',
                fontSize: 183,
              },
              {
                id: 'n1060',
                type: 'text',
                name: '主标题第二行',
                content: '街机吧',
                fontSize: 188,
              },
            ],
          },
        ],
      },
    ],
  };
}

test('finds arcade board by exact name and prioritizes replace-image and title layers', () => {
  const doc = sampleTenCoversFixture();
  const boards = listBoards(doc);
  assert.equal(boards.length, 2);

  const hit = findBoardInDoc(doc, '10 荧光票根 · 周末街机');
  assert.ok(hit);
  assert.equal(hit.node.id, 'n955');

  const { images, texts } = collectEditableLayers(hit.node, doc.images);
  assert.equal(images.length, 1);
  assert.equal(images[0].id, 'n1054');
  assert.equal(images[0].previewUrl, 'data:image/png;base64,AAAA');
  assert.equal(texts[0].id, 'n1060');
  assert.equal(texts[1].id, 'n1061');
});

test('replaces image and text inside target board without mutating sibling boards', () => {
  const doc = sampleTenCoversFixture();
  const imgRes = replaceLayerImageInDoc(doc, 'n1054', 'data:image/png;base64,BBBB');
  assert.match(imgRes.ref, /^op-image:webimg_/);
  assert.equal(doc.images[imgRes.key], 'data:image/png;base64,BBBB');

  const txtRes = updateLayerTextInDoc(doc, 'n1061', { content: '周五通宵', fontSize: 170 });
  assert.equal(txtRes.content, '周五通宵');
  assert.equal(txtRes.fontSize, 170);

  // Sibling board stays untouched.
  assert.equal(doc.pages[0].children[0].children.length, 0);
});

test('resolves op-image refs in exported SVG and parses dimensions', () => {
  const svg =
    '<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1440" viewBox="0 0 1080 1440"><image href="op-image:k1"/></svg>';
  const resolved = resolveInlineOpImages(svg, { images: { k1: 'data:image/png;base64,CCCC' } });
  assert.ok(resolved.includes('href="data:image/png;base64,CCCC"'));
  assert.deepEqual(parseSvgDimensions(resolved), { width: 1080, height: 1440 });
  assert.equal(sanitizeDownloadName('10 荧光票根 · 周末街机', '.png'), '10-荧光票根-·-周末街机.png');
});

test('creates valid blank copy document', () => {
  const blank = createBlankCopyDocument('测试');
  assert.equal(listBoards(blank).length, 1);
});
