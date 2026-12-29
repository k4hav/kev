// YouTube serves ads from its own domain, so URL blocking cannot stop them.
// This removes the ad data before the player reads it, and skips any ad that still starts.
(() => {
  const AD_KEYS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const clean = data => {
    if (data && typeof data === 'object') {
      for (const item of [data, data.playerResponse]) {
        if (item) for (const key of AD_KEYS) delete item[key];
      }
    }
    return data;
  };

  const parse = JSON.parse;
  JSON.parse = function (...args) { return clean(parse.apply(this, args)); };
  const json = Response.prototype.json;
  Response.prototype.json = function () { return json.call(this).then(clean); };

  let initial;
  Object.defineProperty(window, 'ytInitialPlayerResponse', {
    configurable: true,
    get: () => initial,
    set: value => { initial = clean(value); },
  });

  const HIDE = 'ytd-ad-slot-renderer, ytd-promoted-sparkles-web-renderer, ytd-banner-promo-renderer,' +
    'ytd-in-feed-ad-layout-renderer, #masthead-ad, .ytp-ad-overlay-container { display: none !important; }';

  let mutedByUs = false;
  setInterval(() => {
    if (document.head && !document.getElementById('kev-adblock')) {
      const style = document.createElement('style');
      style.id = 'kev-adblock';
      style.textContent = HIDE;
      document.head.append(style);
    }
    const video = document.querySelector('.html5-video-player.ad-showing video');
    if (video) {
      if (!video.muted) { video.muted = true; mutedByUs = true; }
      if (Number.isFinite(video.duration)) video.currentTime = video.duration;
      document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern')?.click();
    } else if (mutedByUs) {
      const player = document.querySelector('.html5-video-player video');
      if (player) player.muted = false;
      mutedByUs = false;
    }
  }, 250);
})();
