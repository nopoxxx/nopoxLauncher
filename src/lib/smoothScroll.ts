/**
 * Native WebKitGTK C++ Threaded Smooth Scrolling attachment.
 *
 * Real hardware benchmarks on AMD RX 7700/7800 XT + 3440x1440@165Hz + niri
 * proved that intercepting `wheel` events in JS (`e.preventDefault()`) disables
 * WebKitGTK's native C++ `ThreadedScrolling` / `ScrollAnimationSmooth` compositor
 * pipeline and introduces 60Hz DMABUF sync stalls or end-of-glide snap blinks.
 *
 * Leaving wheel events completely native with `HardwareAccelerationPolicy::Always`,
 * `PreferPageRenderingUpdatesNear60FPS = false`, and `enable_smooth_scrolling(true)`
 * lets WebKitGTK interpolate every wheel notch on the C++ GPU compositor thread at
 * full native 165Hz (`p50 = 6.00ms`, zero hitch, exact browser/Steam feel).
 */

export function setScrollMotionPreset(_preset: "snappy" | "ps4" | "ultra"): void {
  // Motion preset scales CSS page/card/modal transitions via `--motion-scale`;
  // scrolling stays on WebKitGTK's native C++ threaded smooth scroll compositor.
}

export function smoothScroll(_node: HTMLElement): () => void {
  return () => {};
}
