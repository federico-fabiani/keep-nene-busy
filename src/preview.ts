import type { PlaygroundBatch } from './playground/input';

export const PLAYGROUND_EVENT = 'playground-input';
export const UNLOCKED_EVENT = 'guard-unlocked';

const bus = new EventTarget();
let stopPreview: (() => void) | null = null;

export function onPreviewEvent<T>(name: string, handler: (payload: T) => void): () => void {
  const listener = (event: Event) => handler((event as CustomEvent<T>).detail);
  bus.addEventListener(name, listener);
  return () => bus.removeEventListener(name, listener);
}

function emit<T>(name: string, detail: T): void {
  bus.dispatchEvent(new CustomEvent<T>(name, { detail }));
}

function ratio(value: number, total: number): number {
  return total > 0 ? value / total : 0.5;
}

function previewVk(code: string): number {
  if (/^Key[A-Z]$/.test(code)) return code.charCodeAt(3);
  if (/^Digit[0-9]$/.test(code)) return code.charCodeAt(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return 0x70 + Number(code.slice(1)) - 1;
  const map: Record<string, number> = {
    Space: 0x20,
    Enter: 0x0d,
    Tab: 0x09,
    Backspace: 0x08,
    Escape: 0x1b,
    ArrowLeft: 0x25,
    ArrowUp: 0x26,
    ArrowRight: 0x27,
    ArrowDown: 0x28,
  };
  return map[code] ?? 0x20;
}

/**
 * Modalità demo (solo browser, mai dentro Tauri): traduce gli eventi reali della
 * pagina in batch per il canvas e sblocca quando viene premuta la combinazione.
 */
export function startPreviewGuard(chord: string[]): void {
  stopPreview?.();

  const held = new Set<string>();
  let pendingMoves: [number, number][] = [];
  let moveFrame = 0;

  const flushMoves = () => {
    moveFrame = 0;
    if (pendingMoves.length === 0) return;
    emit<PlaygroundBatch>(PLAYGROUND_EVENT, {
      keys: [],
      moves: pendingMoves,
      clicks: [],
      wheels: [],
    });
    pendingMoves = [];
  };

  const onPointerMove = (event: PointerEvent) => {
    pendingMoves.push([ratio(event.clientX, window.innerWidth), ratio(event.clientY, window.innerHeight)]);
    if (!moveFrame) moveFrame = requestAnimationFrame(flushMoves);
  };

  const onPointerDown = (event: PointerEvent) => {
    const click: [number, number, number] = [
      ratio(event.clientX, window.innerWidth),
      ratio(event.clientY, window.innerHeight),
      event.button,
    ];
    emit<PlaygroundBatch>(PLAYGROUND_EVENT, { keys: [], moves: [], clicks: [click], wheels: [] });
  };

  const onWheel = (event: WheelEvent) => {
    event.preventDefault();
    const horizontal = Math.abs(event.deltaX) > Math.abs(event.deltaY);
    const wheel: [number, number, number, number] = [
      ratio(event.clientX, window.innerWidth),
      ratio(event.clientY, window.innerHeight),
      -(horizontal ? event.deltaX : event.deltaY),
      horizontal ? 1 : 0,
    ];
    emit<PlaygroundBatch>(PLAYGROUND_EVENT, { keys: [], moves: [], clicks: [], wheels: [wheel] });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    event.preventDefault();
    held.add(event.code);
    if (chord.every((code) => held.has(code))) {
      stop();
      emit(UNLOCKED_EVENT, 'chord');
      return;
    }
    if (event.metaKey) return;
    emit<PlaygroundBatch>(PLAYGROUND_EVENT, {
      keys: [{ vk: previewVk(event.code), repeat: event.repeat }],
      moves: [],
      clicks: [],
      wheels: [],
    });
  };

  const onKeyUp = (event: KeyboardEvent) => {
    held.delete(event.code);
  };

  const onContextMenu = (event: Event) => event.preventDefault();

  function stop() {
    if (stopPreview !== stop) return;
    stopPreview = null;
    if (moveFrame) cancelAnimationFrame(moveFrame);
    moveFrame = 0;
    pendingMoves = [];
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerdown', onPointerDown);
    window.removeEventListener('wheel', onWheel);
    window.removeEventListener('keydown', onKeyDown, true);
    window.removeEventListener('keyup', onKeyUp, true);
    window.removeEventListener('contextmenu', onContextMenu);
  }

  window.addEventListener('pointermove', onPointerMove);
  window.addEventListener('pointerdown', onPointerDown);
  window.addEventListener('wheel', onWheel, { passive: false });
  window.addEventListener('keydown', onKeyDown, true);
  window.addEventListener('keyup', onKeyUp, true);
  window.addEventListener('contextmenu', onContextMenu);
  stopPreview = stop;
}
