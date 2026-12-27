// The web's audio thread (docs/design/audio.md §6.6; docs/dev/client.md "The web's output"):
// an AudioWorkletProcessor that runs the engine's mixer, compiled into `audio.wasm`. It is the
// desktop's callback, moved: between two render quanta it takes what came on its ports, in the
// order it came (a buffer's pieces and its adoption, a forget, from the worker; the commands,
// from the page), and each quantum it mixes 128 frames, planar, and copies them out.
//
// Its memory is made here and fixed: the module's first size, a maximum of the pages the
// worker's instance computed (`layout`), everything made by `worklet_init`, and then the memory
// grown to its maximum, so that nothing on this thread can ever grow it again. `process()`
// makes no object: its views are made once, here, and it returns a constant. Only a quantum
// with news for the worker posts a message: a buffer let go of or a miss, which are rare, and what was
// heard of each stream, five times a second.
//
// The music comes from the worker, rendered ahead, in its order: a stream's beginning, its batches,
// and the stream commands as words. A stream's ring is made in the message handler, never in
// `process()`; what was heard of it goes back as news.

// The module's first size in 64 KiB pages (`BASE_PAGES` in crates/ascmearc-worklet/src/lib.rs;
// `cargo xtask web` checks that they agree).
const BASE_PAGES = 32;
const QUANTUM = 128;

class Mixer extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    this.channels = o.channels;
    this.frames = 0;
    this.worker = null;
    this.port.onmessage = (event) => this.fromPage(event.data);
    try {
      const module = o.module ?? new WebAssembly.Module(o.bytes);
      const memory = new WebAssembly.Memory({ initial: BASE_PAGES, maximum: o.pages });
      this.wasm = new WebAssembly.Instance(module, { env: { memory } }).exports;
      this.ok = this.wasm.worklet_init(sampleRate, o.channels, o.cacheMb) === 1;
      const pages = memory.buffer.byteLength / 65536;
      if (pages < o.pages) memory.grow(o.pages - pages);
      this.memory = memory.buffer;
    } catch (error) {
      this.ok = false;
      this.port.postMessage({ t: 'failed', why: String(error) });
      return;
    }
    if (!this.ok) {
      this.port.postMessage({ t: 'failed', why: `a mixer at ${sampleRate} Hz, ${o.channels} channels` });
      return;
    }
    const w = this.wasm;
    this.out = [];
    for (let c = 0; c < this.channels; c++) {
      this.out.push(new Float32Array(this.memory, w.worklet_out() + c * QUANTUM * 4, QUANTUM));
    }
    this.commands = new Uint32Array(this.memory, w.worklet_commands_at(), w.worklet_commands_room());
    this.piece = new Float32Array(this.memory, w.worklet_piece_at(), w.worklet_piece_room());
    this.batch = new Float32Array(this.memory, w.worklet_batch_at(), w.worklet_batch_room());
  }

  // The page's messages: commands as words, the worker's port, what the page relays from the
  // worker where a port cannot be handed over, and a sync.
  fromPage(m) {
    switch (m.t) {
      case 'commands':
        if (this.ok) {
          this.commands.set(m.words.subarray(0, this.commands.length));
          this.wasm.worklet_commands(Math.min(m.words.length, this.commands.length));
        }
        break;
      case 'port':
        this.worker = m.port;
        this.worker.onmessage = (event) => this.fromWorker(event.data);
        break;
      case 'relayed':
        this.fromWorker(m.m);
        break;
      case 'sync':
        // Round by the worker, behind the news it was sent, or answered here.
        if (m.round) this.worker.postMessage(m);
        else this.synced(m.n);
        break;
    }
  }

  synced(n) {
    const allocations = this.ok ? this.wasm.allocations() : 0;
    const dry = this.ok ? this.wasm.worklet_dry() : 0;
    this.port.postMessage({ t: 'synced', n, frames: this.frames, allocations, dry });
  }

  // The worker's messages, in its order: a buffer begins, its pieces, its adoption; a forget; a
  // stream begins, its batches, and the stream commands; a sync behind them.
  fromWorker(m) {
    if (!this.ok) return;
    const w = this.wasm;
    switch (m.t) {
      case 'buffer':
        w.worklet_place(m.n, m.len);
        break;
      case 'piece':
        this.piece.set(m.data);
        w.worklet_piece(m.data.length);
        break;
      case 'adopt':
        w.worklet_adopt(m.channels, m.lfe ? 1 : 0);
        break;
      case 'forget':
        w.worklet_forget(m.n);
        break;
      case 'tune':
        w.worklet_tune(m.tune, m.rears);
        break;
      case 'batch':
        this.batch.set(m.data);
        w.worklet_batch(m.tune, m.data.length, m.more);
        break;
      case 'streams':
        // A batch is a frame's few commands; one longer than the inbox is cut at it.
        this.commands.set(m.words.subarray(0, this.commands.length));
        w.worklet_streams(Math.min(m.words.length, this.commands.length));
        break;
      case 'sync':
        this.synced(m.n);
        break;
    }
    this.tell(w.worklet_news_count());
  }

  // News for the worker: on its port, or by the page where there is none.
  tell(count) {
    if (count === 0) return;
    const news = new Uint32Array(this.memory, this.wasm.worklet_news(), count).slice();
    this.wasm.worklet_news_taken();
    const message = { t: 'heard', news };
    if (this.worker) this.worker.postMessage(message, [news.buffer]);
    else this.port.postMessage(message, [news.buffer]);
  }

  process(inputs, outputs) {
    if (!this.ok) return true;
    const output = outputs[0];
    const count = this.wasm.worklet_process(QUANTUM);
    for (let c = 0; c < output.length && c < this.channels; c++) output[c].set(this.out[c]);
    this.frames += QUANTUM;
    if (count !== 0) this.tell(count);
    return true;
  }
}

registerProcessor('ascmearc-mixer', Mixer);
