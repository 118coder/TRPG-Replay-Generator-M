/* Layer: Feature (Live2D)
 * Responsibility: Pack/unpack single-file PNG `mwL2` chunk with CRC32 verification (delegates codec to MW.Shared.RigPack).
 * Depends on: MW.Shared.RigPack.
 * Exposes: MW.Features.Live2D.createPack(ctx) -> { pack, unpack }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Live2D = MW.Features.Live2D || {};

  MW.Features.Live2D.createPack = function (ctx) {
    const { limit, fail, paint } = ctx;
    const RP = MW.Shared.RigPack;

    async function pack(model, options) {
      const cover = paint(model, options, 0);
      const png = await new Promise((r) => cover.toBlob(r, 'image/png'));
      if (!png) fail('无法生成透明封面');
      return RP.packChunk({ tag: 'mwL2', png, version: 1, options, view: model.view, parts: model.parts, metaErr: 'Live2D 文件名或动作名过长，请缩短后重试', fail });
    }

    async function unpack(blob) {
      const res = await RP.unpackChunk({ tag: 'mwL2', blob, limit, versions: [1], maxParts: 256, sizeErr: 'Live2D 立绘文件过大', crcErr: 'Live2D 数据校验失败', partErr: 'Live2D 内嵌素材不完整', missingErr: '找不到 Live2D 模型数据，请重新导入', fail });
      return { files: res.files, options: res.options, view: res.view };
    }

    return { pack, unpack };
  };
})();
