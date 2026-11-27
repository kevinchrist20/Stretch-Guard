import { onUnmounted } from "vue";
import { listen } from "@tauri-apps/api/event";

/**
 * Subscribe to a Tauri event for the lifetime of the calling component.
 *
 * The listener is removed automatically on unmount, so views that mount
 * and unmount (e.g. Settings remounting after every break) never
 * accumulate duplicate listeners.
 */
export function useTauriEvent(event, handler) {
  let unlisten = null;
  let disposed = false;

  listen(event, handler).then((fn) => {
    if (disposed) {
      // Component already unmounted before the subscription resolved.
      fn();
    } else {
      unlisten = fn;
    }
  });

  onUnmounted(() => {
    disposed = true;
    unlisten?.();
  });
}
