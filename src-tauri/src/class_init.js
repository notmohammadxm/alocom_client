(() => {
  if (window.top !== window) return;

  let volume = 1;
  let muted = false;

  // Keep the WebView document alive in background where Web Locks are supported.
  // This does not fake document.hasFocus(), visibilityState, focus, or blur events.
  let releaseKeepAlive;
  const keepAliveGate = new Promise((resolve) => {
    releaseKeepAlive = resolve;
  });
  if (navigator.locks && typeof navigator.locks.request === "function") {
    navigator.locks
      .request("alocom-client-background-keepalive", { mode: "exclusive" }, () => keepAliveGate)
      .catch(() => {});
  }
  window.addEventListener("pagehide", () => {
    if (releaseKeepAlive) releaseKeepAlive();
  }, { once: true });

  const applyTo = (element) => {
    if (!(element instanceof HTMLMediaElement)) return;
    try {
      element.volume = volume;
      element.muted = muted;
    } catch (_) {
      // Some protected media elements may reject volume changes.
    }
  };

  const scan = (root) => {
    if (root instanceof HTMLMediaElement) applyTo(root);
    if (root && typeof root.querySelectorAll === "function") {
      root.querySelectorAll("audio,video").forEach(applyTo);
    }
  };

  window.__alocomSetMedia = (nextVolume, nextMuted) => {
    const parsed = Number(nextVolume);
    volume = Number.isFinite(parsed) ? Math.max(0, Math.min(1, parsed)) : 1;
    muted = Boolean(nextMuted);
    scan(document);
  };

  document.addEventListener("play", (event) => applyTo(event.target), true);
  document.addEventListener("volumechange", (event) => {
    if (event.target instanceof HTMLMediaElement) applyTo(event.target);
  }, true);

  const observer = new MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) scan(node);
    }
  });
  observer.observe(document, { childList: true, subtree: true });
  document.addEventListener("DOMContentLoaded", () => scan(document), { once: true });
})();