// Rune's web bridge observes pointer timestamps in window capture. Dispatch
// through the canvas so it and winit see the same position, time and contact.
const forwarded = Symbol('mouse pan');

function dispatch(pointer, type, pointerType, x, y, timeStamp) {
  const { ctrlKey, shiftKey, altKey, metaKey } = pointer.source;
  const moving = type === 'pointermove';
  const held = type === 'pointerdown' || (moving && pointerType === 'touch');
  const event = new PointerEvent(type, {
    pointerId: pointer.id, pointerType, isPrimary: true, cancelable: true,
    ctrlKey, shiftKey, altKey, metaKey,
    clientX: pointer.left + x, clientY: pointer.top + y,
    button: moving ? -1 : 0, buttons: held ? 1 : 0, pressure: held ? 0.5 : 0,
  });
  event[forwarded] = true;
  Object.defineProperties(event, {
    timeStamp: { value: timeStamp }, offsetX: { value: x }, offsetY: { value: y },
  });
  if (moving) {
    // Preserve hardware samples for Rune's fling tracker. Chromium reports
    // an empty list on synthetic moves, which winit would otherwise drop.
    const samples = held && pointer.source.getCoalescedEvents?.();
    const moves = samples?.length ? samples : [event];
    Object.defineProperty(event, 'getCoalescedEvents', { value: () => moves });
  }
  pointer.canvas.dispatchEvent(event);
}

export function forwardTouch(pointer, type, x, y, timeStamp) {
  if (type === 'pointerdown') {
    dispatch(pointer, 'pointercancel', 'mouse', x, y, timeStamp);
    pointer.canvas.toggleAttribute('data-panning', true);
  } else if (type !== 'pointermove') {
    pointer.canvas.removeAttribute('data-panning');
  }
  dispatch(pointer, type, 'touch', x, y, timeStamp);
  if (type === 'pointerup') dispatch(pointer, 'pointermove', 'mouse', x, y, timeStamp);
}

export function installMousePan(canvasId, pan) {
  const canvas = document.getElementById(canvasId);
  const contacts = new Set();
  let mouse = null;

  function cancel() {
    const pointer = mouse;
    mouse = null;
    if (pointer && !pan.input(pointer, 'pointercancel', 0, 0, performance.now())) {
      dispatch(pointer, 'pointercancel', 'mouse', 0, 0, performance.now());
    }
  }

  // Let a real touch or pen take over before Rune sees its pointerdown.
  window.addEventListener('pointerdown', event => {
    if (event[forwarded] || event.target !== canvas || event.pointerType === 'mouse') return;
    cancel();
    contacts.add(event.pointerId);
  }, true);
  for (const type of ['pointerup', 'pointercancel']) {
    window.addEventListener(type, event => {
      if (!event[forwarded]) contacts.delete(event.pointerId);
    }, true);
  }

  function route(event) {
    if (event[forwarded] || event.pointerType !== 'mouse') return;
    const { type, pointerId: id, button, buttons } = event;
    if (type === 'pointerdown') {
      cancel();
      if (contacts.size || button !== 0 || buttons !== 1 || event.ctrlKey ||
          event.altKey || event.metaKey || event.shiftKey || document.pointerLockElement) return;
      // winit captures this real mouse down, including moves outside the canvas.
      mouse = { canvas, id, left: event.clientX - event.offsetX, top: event.clientY - event.offsetY };
    }
    if (!mouse || mouse.id !== id) return;
    if (type === 'pointermove' && buttons !== 1) {
      cancel();
      return;
    }
    const pointer = mouse;
    pointer.source = event;
    if (type !== 'pointerdown' && type !== 'pointermove') mouse = null;
    if (pan.input(pointer, type, event.offsetX, event.offsetY, event.timeStamp)) {
      event.stopImmediatePropagation();
    }
  }

  for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'lostpointercapture']) {
    canvas.addEventListener(type, route, true);
  }
  function reset() {
    contacts.clear();
    cancel();
  }
  window.addEventListener('blur', reset);
  window.addEventListener('pagehide', reset);
  document.addEventListener('visibilitychange', () => { if (document.hidden) reset(); });
}
