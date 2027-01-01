// Stops the "you clicked this" reports that links and pages send in the background.
(() => {
  Navigator.prototype.sendBeacon = () => true;
  const strip = (event) => {
    for (const node of event.composedPath()) {
      if (node.nodeName === 'A' || node.nodeName === 'AREA') node.removeAttribute('ping');
    }
  };
  addEventListener('click', strip, true);
  addEventListener('auxclick', strip, true);
})();
