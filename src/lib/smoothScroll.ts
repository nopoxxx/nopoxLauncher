/**
 * Frame-rate-independent (60–240Hz) smooth wheel inertia Svelte 5 attachment for WebKitGTK Linux.
 * Smooths discrete mouse wheel steps while yielding gracefully to nested scrollables,
 * Ctrl+wheel zoom, and high-resolution touchpad pixel scrolling.
 */
export function smoothScroll(node: HTMLElement): () => void {
  let targetY = node.scrollTop;
  let currentY = node.scrollTop;
  let rafId: number | null = null;
  let lastTime = 0;

  function hasInnerScrollable(target: EventTarget | null, deltaY: number): boolean {
    let el = target as HTMLElement | null;
    while (el && el !== node) {
      const style = getComputedStyle(el);
      const oy = style.overflowY;
      if ((oy === "auto" || oy === "scroll") && el.scrollHeight > el.clientHeight + 2) {
        const canDown = deltaY > 0 && el.scrollTop + el.clientHeight < el.scrollHeight - 1;
        const canUp = deltaY < 0 && el.scrollTop > 1;
        if (canDown || canUp) return true;
      }
      el = el.parentElement;
    }
    return false;
  }

  function step(now: number) {
    const dt = lastTime ? Math.min(0.05, (now - lastTime) / 1000) : 0.016;
    lastTime = now;

    // Silky PS4-style weighted deceleration glide (60–240Hz invariant)
    const factor = 1 - Math.exp(-7.5 * dt);
    const diff = targetY - currentY;

    if (Math.abs(diff) < 0.25) {
      currentY = targetY;
      node.scrollTop = targetY;
      rafId = null;
      lastTime = 0;
      return;
    }

    currentY += diff * factor;
    node.scrollTop = currentY;
    rafId = requestAnimationFrame(step);
  }

  function onWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (node.scrollHeight <= node.clientHeight + 2) return;
    if (hasInnerScrollable(e.target, e.deltaY)) return;

    let dy = e.deltaY;
    if (e.deltaMode === 1) dy *= 38;
    else if (e.deltaMode === 2) dy *= node.clientHeight * 0.85;

    if (e.deltaMode === 0 && Math.abs(dy) < 14) return;

    e.preventDefault();

    if (rafId === null) {
      currentY = node.scrollTop;
      targetY = node.scrollTop;
    }

    const maxScroll = Math.max(0, node.scrollHeight - node.clientHeight);
    targetY = Math.max(0, Math.min(maxScroll, targetY + dy * 1.22));

    if (rafId === null) {
      lastTime = 0;
      rafId = requestAnimationFrame(step);
    }
  }

  function onPointerDown() {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
      lastTime = 0;
    }
  }

  node.addEventListener("wheel", onWheel, { passive: false });
  node.addEventListener("pointerdown", onPointerDown, { passive: true });

  return () => {
    node.removeEventListener("wheel", onWheel);
    node.removeEventListener("pointerdown", onPointerDown);
    if (rafId !== null) cancelAnimationFrame(rafId);
  };
}
