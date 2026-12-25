(typeof addToLibrary === "function"
  ? addToLibrary
  : function (obj) { mergeInto(LibraryManager.library, obj); })({
  xianting_gizlet_input_v1: function (ptr) {
    const input = globalThis.gizletInput;
    const word = ptr >> 2;
    if (!input) {
      HEAPU32.fill(0, word, word + 13);
      return 0;
    }
    const s = input.poll();
    HEAPU32[word] = s.bits >>> 0;
    HEAPU32[word + 1] = s.pressBits >>> 0;
    HEAPF32.set([...s.sticks, ...s.raw, ...s.triggers], word + 2);
    HEAPU32[word + 12] = s.keyboardIsGamepad ? 1 : 0;
    return 1;
  },
  xianting_screen_pixels: function (axis) {
    const viewport = globalThis.gizletViewport;
    if (viewport) {
      return axis === 0 ? viewport.pixelWidth : viewport.pixelHeight;
    }
    const canvas = document.querySelector("#canvas");
    if (!canvas) return axis === 0 ? 1024 : 576;
    const size = axis === 0 ? canvas.clientWidth : canvas.clientHeight;
    const px = Math.round(size * (globalThis.devicePixelRatio || 1));
    return Math.max(1, px || (axis === 0 ? 1024 : 576));
  },
  xianting_report_ready: function () {
    if (typeof globalThis.xiantingReady === "function") {
      globalThis.xiantingReady();
    }
  },
});
