// The page's side of the web's sound (docs/design/audio.md §6.6; docs/dev/client.md "The web's
// output"). The engine's web host (`host/web_sound.rs`) imports `start` from here; it makes the
// context, the worklet's node, and the worker, and forwards what the game says should sound.
// **No sample is made, mixed, or read on the page's thread**: the worker renders, the worklet
// mixes, and the page only passes messages.
//
// - The rate is the context's, the browser's own. The node has one output of the destination's
//   channel count, which is set to that count, `discrete` and `explicit`, so that the browser
//   passes each channel through as the mixer wrote it (the layouts are the mixer's, in wasm).
// - The module is compiled here, off the page's thread (`compileStreaming`), and handed to the
//   worker and to the worklet; a browser that will not pass a Module to the worklet gets its
//   bytes instead, compiled there.
// - The worker's buffers go to the worklet on a MessagePort the page hands each an end of; a
//   browser that will not hand a port to the worklet's scope has the page relay them.
// - The music (docs/design/music.md §11.4): each piece's packed bytes and the other stream
//   commands, as words, go to the worker, which builds the piece and passes every command on to
//   the worklet behind the piece it names, on the same road as the buffers: one order.
// - Autoplay: the context starts suspended. It is resumed inside a gesture's own handler, from
//   listeners on the canvas that stay until the context runs, and come back when it is
//   suspended or interrupted while the page is shown. A hidden page suspends it.

// Beside the page (`cargo xtask web` copies them there).
const MODULE = 'audio.wasm';
const PROCESSOR = 'audio-processor.js';
const WORKER = 'audio-worker.js';

// The events that may be a user's activation: a pointerdown of a touch or a pen is not one (its
// pointerup and touchend are), nor is Escape's keydown; the listeners stay until one is.
const GESTURES = ['keydown', 'pointerdown', 'pointerup', 'touchend'];

// The mixer on `context` (any BaseAudioContext: the page's, or a test's offline one), with its
// worker. Resolves to the sound, or rejects with why there is none. `relay`: the page passes the
// worker's messages on, as for a browser that will not hand a port to the worklet.
export async function connect(context, { cacheMb, relay = false, base = '' }) {
  if (!context.audioWorklet || typeof AudioWorkletNode === 'undefined') {
    throw new Error('this browser has no AudioWorklet');
  }
  const module = await WebAssembly.compileStreaming(fetch(base + MODULE)).catch((error) => {
    throw new Error(`${MODULE} did not load, which needs WebAssembly SIMD (${error.message})`);
  });
  await context.audioWorklet.addModule(base + PROCESSOR);
  const destination = context.destination;
  const channels = Math.max(1, destination.maxChannelCount || destination.channelCount);
  destination.channelCount = channels;
  destination.channelCountMode = 'explicit';
  destination.channelInterpretation = 'discrete';

  const worker = new Worker(base + WORKER);
  const layout = new Promise((resolve, reject) => {
    worker.onmessage = (event) => {
      if (event.data.t === 'layout') resolve(event.data.pages);
    };
    worker.onerror = (event) => reject(new Error(`the audio worker failed: ${event.message}`));
  });
  worker.postMessage({ t: 'start', module, rate: context.sampleRate, cacheMb, channels });
  const pages = await layout;

  const options = (wasm) => ({
    numberOfInputs: 0,
    numberOfOutputs: 1,
    outputChannelCount: [channels],
    processorOptions: { ...wasm, pages, channels, cacheMb },
  });
  let node;
  try {
    node = new AudioWorkletNode(context, 'ascmearc-mixer', options({ module }));
  } catch {
    console.info('audio: this browser will not pass a compiled module to the worklet; it compiles the bytes');
    const bytes = await (await fetch(base + MODULE)).arrayBuffer();
    node = new AudioWorkletNode(context, 'ascmearc-mixer', options({ bytes }));
  }
  node.connect(destination);
  const sound = new Sound(context, node, worker, channels);

  if (!relay) {
    try {
      const road = new MessageChannel();
      node.port.postMessage({ t: 'port', port: road.port1 }, [road.port1]);
      worker.postMessage({ t: 'port', port: road.port2 }, [road.port2]);
    } catch {
      console.info('audio: this browser will not hand a port to the worklet; the page relays the buffers');
      relay = true;
    }
  }
  if (relay) worker.postMessage({ t: 'relay' });
  sound.relay = relay;
  return sound;
}

// The sound of one context: what the host and the tests send it, and what it says back.
export class Sound {
  constructor(context, node, worker, channels) {
    this.context = context;
    this.node = node;
    this.worker = worker;
    this.channels = channels;
    this.failed = null;
    this.halted = false;
    this.syncs = new Map();
    // The streams that began since the host last asked: a slot, a piece, and seconds late, of each.
    this.started = [];
    this.relay = false;
    node.port.onmessage = (event) => this.fromWorklet(event.data);
    node.onprocessorerror = () => this.fail('the mixer stopped');
    // The effects made so far play on.
    worker.onerror = (event) => {
      if (!this.halted) console.info(`audio: the worker stopped, and with it the music: ${event.message}`);
      this.halted = true;
    };
    worker.onmessage = (event) => {
      const m = event.data;
      // The worker's messages for the worklet, where the page relays them.
      if (m.t === 'relay') {
        node.port.postMessage({ t: 'relayed', m: m.m }, m.m.data ? [m.m.data.buffer] : []);
      } else if (m.t === 'started') {
        this.started.push(m.slot, m.piece, m.late);
      }
    };
  }

  fromWorklet(m) {
    if (m.t === 'synced') {
      this.allocations = m.allocations;
      this.dry = m.dry;
      this.syncs.get(m.n)?.(m.frames);
      this.syncs.delete(m.n);
    } else if (m.t === 'heard') {
      // Relayed: the worklet had no port to the worker.
      this.worker.postMessage(m, [m.news.buffer]);
    } else if (m.t === 'failed') {
      this.fail(m.why);
    }
  }

  fail(why) {
    if (!this.failed) console.info(`no sound: ${why}`);
    this.failed = why;
  }

  // A frame's commands, as words (the engine's `audio/wire.rs`); `words` is copied.
  commands(words) {
    const copy = Uint32Array.from(words);
    this.node.port.postMessage({ t: 'commands', words: copy }, [copy.buffer]);
  }

  // The sound set's bytes, to render; copied.
  sounds(bytes) {
    const copy = Uint8Array.from(bytes);
    this.worker.postMessage({ t: 'sounds', bytes: copy }, [copy.buffer]);
  }

  // A piece's packed bytes, of a maker's `kind`, to build; copied.
  load(piece, kind, bytes) {
    const copy = Uint8Array.from(bytes);
    this.worker.postMessage({ t: 'load', piece, kind, bytes: copy }, [copy.buffer]);
  }

  // Stream commands but the loads, as words (the engine's `audio/wire.rs`); copied.
  streams(words) {
    const copy = Uint32Array.from(words);
    this.worker.postMessage({ t: 'streams', words: copy }, [copy.buffer]);
  }

  // Resolves, with the frames the worklet had rendered, when everything sent before it on that
  // road has reached the worklet: `node`, the commands; `worker`, every buffer and piece the
  // worker had to make and every stream command (it answers once it has nothing left to do).
  // `round`: by the worklet to the worker and back, so the worker has heard what was played by then.
  // `allocations` is then the worklet module's count of its allocator's calls, and `dry` the frames of
  // silence played for music that came too late.
  sync(road) {
    const n = (this.syncN = (this.syncN ?? 0) + 1);
    const done = new Promise((resolve) => this.syncs.set(n, resolve));
    (road === 'worker' ? this.worker : this.node.port).postMessage({ t: 'sync', n, round: road === 'round' });
    return done;
  }
}

// The page's sound, for the engine's web host: a context at the browser's rate, made now (it
// starts suspended), resumed on the player's first gesture on `canvas`. What it returns is the
// host's handle: `commands`, `sounds`, `load`, `streams`, `started`, `rate` (0 until the context runs
// with its mixer), and `stop`, for good. The host sends no stream command before it runs.
export function start(canvas, cacheMb) {
  const host = {
    sound: null, rate: () => 0, commands: () => {}, sounds: () => {}, load: () => {}, streams: () => {},
    started: () => [],
    stop: () => {},
  };
  const Context = globalThis.AudioContext;
  if (!Context || typeof AudioWorkletNode === 'undefined') {
    console.info('no sound: this browser has no AudioWorklet');
    return host;
  }
  const context = new Context();
  const shown = () => document.visibilityState === 'visible';
  const resume = () => {
    if (context.state !== 'running' && context.state !== 'closed' && shown()) {
      context.resume().catch(() => {});
    }
  };
  const listen = () => GESTURES.forEach((name) => canvas.addEventListener(name, resume, true));
  const unlisten = () => GESTURES.forEach((name) => canvas.removeEventListener(name, resume, true));
  const mark = () => { document.documentElement.dataset.audio = context.state; };
  listen();
  mark();
  context.addEventListener('statechange', () => {
    mark();
    if (context.state === 'running') unlisten();
    else if (shown() && (context.state === 'suspended' || context.state === 'interrupted')) {
      resume();
      listen();
    }
  });
  document.addEventListener('visibilitychange', () => {
    if (shown()) {
      resume();
      listen();
    } else if (context.state === 'running') {
      context.suspend();
    }
  });
  let held = null;
  connect(context, { cacheMb })
    .then((sound) => {
      host.sound = sound;
      if (held) sound.sounds(held);
      held = null;
    })
    .catch((error) => console.info(`no sound: ${error.message ?? error}`));
  host.rate = () => (host.sound && !host.sound.failed && context.state === 'running' ? context.sampleRate : 0);
  host.commands = (words) => host.sound?.commands(words);
  host.load = (piece, kind, bytes) => host.sound?.load(piece, kind, bytes);
  host.streams = (words) => host.sound?.streams(words);
  host.started = () => host.sound?.started.splice(0) ?? [];
  host.stop = () => { context.close().catch(() => {}); };
  host.sounds = (bytes) => {
    if (host.sound) host.sound.sounds(bytes);
    else held = Uint8Array.from(bytes);
  };
  return host;
}
