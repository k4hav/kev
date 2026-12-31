// Makes it harder for websites to recognise this computer by how it draws, sounds and
// reports itself. The small changes differ per site and per run of Kev.
(() => {
  const SESSION = __SEED__;
  let seed = SESSION;
  for (const c of location.hostname) seed = (Math.imul(seed, 31) + c.charCodeAt(0)) >>> 0;

  const replace = (object, name, make) => {
    const original = object && object[name];
    if (typeof original === 'function') object[name] = make(original);
  };
  const report = (name, value) => {
    try {
      Object.defineProperty(Navigator.prototype, name, { configurable: true, get: () => value });
    } catch {}
  };
  report('hardwareConcurrency', 8);
  report('globalPrivacyControl', true);

  // Canvas: flip the lowest bit of a few pixels, which nobody can see
  const scramble = data => {
    let next = seed || 1;
    for (let i = 0; i + 3 < data.length; i += 4 * 97) {
      next = (Math.imul(next, 1103515245) + 12345) >>> 0;
      data[i + ((next >>> 8) % 3)] ^= (next >>> 16) & 1;
    }
  };
  const canvas = window.HTMLCanvasElement && HTMLCanvasElement.prototype;
  const context = window.CanvasRenderingContext2D && CanvasRenderingContext2D.prototype;
  if (canvas && context) {
    const read = context.getImageData;
    replace(context, 'getImageData', original => function (...args) {
      const image = original.apply(this, args);
      scramble(image.data);
      return image;
    });
    // A changed copy, so that the page's own canvas is never touched
    const copy = source => {
      if (!source.width || !source.height) return source;
      const other = document.createElement('canvas');
      other.width = source.width;
      other.height = source.height;
      const pen = other.getContext('2d');
      pen.drawImage(source, 0, 0);
      const image = read.call(pen, 0, 0, other.width, other.height);
      scramble(image.data);
      pen.putImageData(image, 0, 0);
      return other;
    };
    for (const name of ['toDataURL', 'toBlob']) {
      replace(canvas, name, original => function (...args) {
        return original.apply(copy(this), args);
      });
    }
  }

  // WebGL: do not name the graphics card
  for (const type of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    replace(type && type.prototype, 'getParameter', original => function (key) {
      if (key === 37445) return 'WebKit';
      if (key === 37446) return 'WebKit WebGL';
      return original.call(this, key);
    });
  }

  // Audio: far too quiet to hear
  const changed = new WeakSet();
  replace(window.AudioBuffer && AudioBuffer.prototype, 'getChannelData', original => function (channel) {
    const samples = original.call(this, channel);
    if (!changed.has(samples)) {
      changed.add(samples);
      for (let i = seed % 100; i < samples.length; i += 100) samples[i] += 1e-7;
    }
    return samples;
  });
})();
