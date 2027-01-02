// Tells the toolbar which icon this site has. The page fetches it itself, so a
// private tab or a proxy is respected and nothing is requested from elsewhere.
(() => {
  const send = window.ipc && window.ipc.postMessage.bind(window.ipc);
  if (!send || !/^https?:$/.test(location.protocol)) return;
  const report = async () => {
    const link = [...document.querySelectorAll('link[rel~="icon" i]')].pop();
    const address = new URL(link?.href || '/favicon.ico', location.href).href;
    try {
      const answer = await fetch(address, { cache: 'force-cache' });
      const picture = await answer.blob();
      if (!answer.ok || !picture.type.startsWith('image/') || picture.size > 100000) return;
      const reader = new FileReader();
      reader.onload = () => send('TOKEN icon:' + reader.result);
      reader.readAsDataURL(picture);
    } catch {
      // The icon lives on another server that does not let pages read it
      send('TOKEN icon:' + address);
    }
  };
  if (document.readyState === 'complete') report();
  else addEventListener('load', report, { once: true });
})();
