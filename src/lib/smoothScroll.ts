/**
 * High-refresh-rate (60–240Hz+) PS4-style weighted smooth wheel scrolling
 * with GPU subpixel interpolation for WebKitGTK Linux.
 *
 * Eliminates both discrete wheel steps and integer `scrollTop` pixel-snapping
 * jitter during slow deceleration tails by combining integer `scrollTop` with
 * fractional `translate3d(0, -frac px, 0)` on direct flow children.
 */
let scrollDamping = 8.2;

export function setScrollMotionPreset(preset: "snappy" | "ps4" | "ultra"): void {
  scrollDamping = preset === "snappy" ? 13.5 : preset === "ultra" ? 5.6 : 8.2;
}

export function smoothScroll(node: HTMLElement): () => void {
  let targetY = node.scrollTop;
  let currentY = node.scrollTop;
  let lastIntY = Math.floor(node.scrollTop);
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

  function applySubpixel(frac: number) {
    const val = frac > 0.002 ? `translate3d(0, -${frac.toFixed(3)}px, 0)` : "";
    const children = node.children;
    for (let i = 0; i < children.length; i++) {
      const child = children[i] as HTMLElement;
      child.style.transform = val;
    }
  }

  function clearSubpixel() {
    const children = node.children;
    for (let i = 0; i < children.length; i++) {
      const child = children[i] as HTMLElement;
      if (child.style.transform) child.style.transform = "";
    }
  }

  function stopAnimation(syncToDom: boolean) {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    lastTime = 0;
    clearSubpixel();
    if (syncToDom) {
      currentY = node.scrollTop;
      targetY = node.scrollTop;
      lastIntY = Math.floor(node.scrollTop);
    }
  }

  function step(now: number) {
    const dt = lastTime ? Math.min(0.05, (now - lastTime) / 1000) : 0.008;
    lastTime = now;

    // Silky PS4-style weighted deceleration glide (refresh-rate invariant)
    const factor = 1 - Math.exp(-scrollDamping * dt);
    const diff = targetY - currentY;

    if (Math.abs(diff) < 0.18) {
      const finalY = Math.round(targetY);
      lastIntY = finalY;
      node.scrollTop = finalY;
      currentY = finalY;
      targetY = finalY;
      clearSubpixel();
      rafId = null;
      lastTime = 0;
      return;
    }

    currentY += diff * factor;
    const maxScroll = Math.max(0, node.scrollHeight - node.clientHeight);
    if (currentY < 0) currentY = 0;
    else if (currentY > maxScroll) currentY = maxScroll;

    const intY = Math.floor(currentY);
    const frac = intY >= maxScroll ? 0 : currentY - intY;

    if (intY !== lastIntY) {
      lastIntY = intY;
      node.scrollTop = intY;
    }

    applySubpixel(frac);
    rafId = requestAnimationFrame(step);
  }

  function onWheel(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey || e.shiftKey) return;
    if (node.scrollHeight <= node.clientHeight + 2) return;
    if (hasInnerScrollable(e.target, e.deltaY)) return;

    let dy = e.deltaY;
    if (e.deltaMode === 1) dy *= 38;
    else if (e.deltaMode === 2) dy *= node.clientHeight * 0.85;

    // Let high-resolution pixel touchpads scroll natively
    if (e.deltaMode === 0 && Math.abs(dy) < 14) return;

    e.preventDefault();

    if (rafId === null) {
      currentY = node.scrollTop;
      targetY = node.scrollTop;
      lastIntY = Math.floor(node.scrollTop);
    }

    const maxScroll = Math.max(0, node.scrollHeight - node.clientHeight);
    targetY = Math.max(0, Math.min(maxScroll, targetY + dy * 1.24));

    if (rafId === null) {
      lastTime = 0;
      rafId = requestAnimationFrame(step);
    }
  }

  function onPointerDown() {
    if (rafId !== null) {
      stopAnimation(true);
    }
  }

  function onNativeScroll() {
    if (rafId !== null && Math.abs(node.scrollTop - lastIntY) > 2) {
      stopAnimation(true);
    }
  }

  node.addEventListener("wheel", onWheel, { passive: false });
  node.addEventListener("pointerdown", onPointerDown, { passive: true });
  node.addEventListener("scroll", onNativeScroll, { passive: true });

  return () => {
    node.removeEventListener("wheel", onWheel);
    node.removeEventListener("pointerdown", onPointerDown);
    node.removeEventListener("scroll", onNativeScroll);
    stopAnimation(false);
  };
}
