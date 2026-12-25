const canvas = document.querySelector("#canvas");
const statusText = document.querySelector("#status");

var Module = {
  canvas,
  onAbort(reason) {
    if (statusText) {
      statusText.hidden = false;
      statusText.textContent = `Game could not start: ${reason}`;
    }
  },
};

globalThis.xiantingReady = function () {
  if (!canvas.dataset.ready && !globalThis.gizletInput?.hosted) {
    canvas.focus({ preventScroll: true });
  }
  canvas.dataset.ready = "true";
  if (statusText) statusText.hidden = true;
};
