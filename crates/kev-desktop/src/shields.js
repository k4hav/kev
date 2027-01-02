// Switches from the Privacy Centre that these engines cannot turn off themselves.
(() => {
  const off = __OFF__;
  const gone = (object, names) => {
    for (const name of names) {
      try {
        Object.defineProperty(object, name, { configurable: false, get: () => undefined });
      } catch {}
    }
  };
  const replace = (object, name, value) => {
    try {
      if (object && name in object) object[name] = value;
    } catch {}
  };
  const refused = () => Promise.reject(new DOMException('Blocked by Kev', 'NotAllowedError'));

  if (off.webgl) {
    for (const type of [window.HTMLCanvasElement, window.OffscreenCanvas]) {
      const original = type && type.prototype.getContext;
      if (original) {
        type.prototype.getContext = function (kind, ...rest) {
          return /webgl|webgpu/i.test(kind) ? null : original.call(this, kind, ...rest);
        };
      }
    }
    gone(Navigator.prototype, ['gpu']);
  }
  if (off.webaudio) gone(window, ['AudioContext', 'webkitAudioContext', 'OfflineAudioContext']);
  if (off.webrtc) {
    gone(window, ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel']);
  }
  if (off.storage) gone(window, ['localStorage', 'sessionStorage', 'indexedDB', 'caches']);
  if (off.location && window.Geolocation) {
    const denied = (ok, fail) => fail && fail({ code: 1, message: 'Blocked by Kev' });
    replace(Geolocation.prototype, 'getCurrentPosition', denied);
    replace(Geolocation.prototype, 'watchPosition', (ok, fail) => (denied(ok, fail), 0));
  }
  if (off.camera && window.MediaDevices) {
    replace(MediaDevices.prototype, 'getUserMedia', refused);
    replace(MediaDevices.prototype, 'getDisplayMedia', refused);
  }
  if (off.notifications && window.Notification) {
    replace(Notification, 'requestPermission', () => Promise.resolve('denied'));
    try {
      Object.defineProperty(Notification, 'permission', { get: () => 'denied' });
    } catch {}
  }
  if (off.popups) {
    const open = window.open;
    window.open = function (...args) {
      const clicked = navigator.userActivation ? navigator.userActivation.isActive : true;
      return clicked ? open.apply(this, args) : null;
    };
  }
})();
