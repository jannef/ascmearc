// The web's set-up thread (docs/design/audio.md §2.3, §6.6; docs/dev/client.md "The web's
// output"): a dedicated worker with its own instance of `audio.wasm`. It renders the sound set's
// buffers at the context's rate, a bounded step at a time, and sends each to the worklet in
// pieces of 64 KiB, transferred, keeping nothing; between two runs of steps it takes its
// messages, so nothing sent to it waits long. It hears back from the worklet what was let go
// of and what a play missed. Its memory grows as it renders.
//
// The music comes first: the page posts each piece's packed bytes and the other stream commands as
// words; the module builds the piece for the context's rate and renders its streams ahead of what the
// worklet says was heard, a batch at a time, and the commands go behind the batches they need.
//
// Its road to the worklet is a MessagePort the page hands each an end of; where a browser will
// not hand a port to a worklet, the page relays instead (`relay`), each buffer transferred both
// times, in this worker's order.

// The module's first size in 64 KiB pages (`BASE_PAGES` in crates/ascmearc-worklet/src/lib.rs).
const BASE_PAGES = 32;
// How long one run of steps may take before the worker looks at its messages, in ms.
const RUN_MS = 4;

let wasm = null;
let memory = null;
let worklet = null;
let scheduled = false;
// The next run, by a message to itself: a timer would wait 4 ms after each.
const next = new MessageChannel();
next.port1.onmessage = run;
// Syncs waiting for the work before them to be sent.
let syncs = [];

// Posts to the worklet: on the port, or to the page to pass on.
function send(message, transfer = []) {
  if (worklet) worklet.postMessage(message, transfer);
}

onmessage = (event) => {
  const m = event.data;
  switch (m.t) {
    case 'start': {
      memory = new WebAssembly.Memory({ initial: BASE_PAGES, maximum: 65536 });
      wasm = new WebAssembly.Instance(m.module, { env: { memory } }).exports;
      wasm.worker_start(m.rate, m.cacheMb);
      postMessage({ t: 'layout', pages: wasm.layout(m.rate, m.channels, m.cacheMb) });
      break;
    }
    case 'port':
      worklet = m.port;
      worklet.onmessage = (e) => heard(e.data);
      break;
    case 'relay':
      worklet = { postMessage: (message, transfer) => postMessage({ t: 'relay', m: message }, transfer) };
      break;
    case 'heard':
      heard(m);
      break;
    case 'sounds': {
      const at = wasm.worker_inbox(m.bytes.length);
      new Uint8Array(memory.buffer, at, m.bytes.length).set(m.bytes);
      const count = wasm.worker_load();
      console.info(count < 0 ? 'audio: the sound set was refused' : `audio: ${count} buffers to make`);
      break;
    }
    case 'load': {
      const at = wasm.worker_inbox(m.bytes.length);
      new Uint8Array(memory.buffer, at, m.bytes.length).set(m.bytes);
      wasm.worker_piece(m.piece, m.kind);
      break;
    }
    case 'streams': {
      const at = wasm.worker_words(m.words.length);
      new Uint32Array(memory.buffer, at, m.words.length).set(m.words);
      wasm.worker_streams(performance.now());
      break;
    }
    case 'sync':
      // Answered behind everything sent before it on this road: once the work it found is done.
      syncs.push(m.n);
      break;
  }
  schedule();
};

// The worklet's news: pairs of what it heard and a buffer's or a stream's number; or a sync that the
// page sent round by it.
function heard(m) {
  if (m.t === 'sync') {
    syncs.push(m.n);
    schedule();
  }
  if (m.t !== 'heard') return;
  for (let i = 0; i + 1 < m.news.length; i += 2) wasm.worker_heard(m.news[i], m.news[i + 1]);
  schedule();
}

function schedule() {
  if (scheduled || !wasm || !worklet) return;
  scheduled = true;
  next.port2.postMessage(0);
}

function idle() {
  for (const n of syncs) send({ t: 'sync', n });
  syncs = [];
}

// The module's last line for the log.
function why() {
  return new TextDecoder().decode(new Uint8Array(memory.buffer, wasm.worker_why(), wasm.worker_why_len()));
}

function run() {
  scheduled = false;
  const until = performance.now() + RUN_MS;
  while (performance.now() < until) {
    const code = wasm.worker_step(performance.now());
    if (code === 0) return idle();
    // The memory may have grown in the step: views are made after it.
    const record = new Uint32Array(memory.buffer, wasm.worker_record(), 5);
    if (code === 2) {
      const [n, channels, lfe, at, len] = record;
      send({ t: 'buffer', n, len });
      const samples = new Float32Array(memory.buffer, at, len);
      const piece = wasm.worklet_piece_room();
      for (let i = 0; i < len; i += piece) {
        const data = samples.slice(i, Math.min(i + piece, len));
        send({ t: 'piece', data }, [data.buffer]);
      }
      send({ t: 'adopt', channels, lfe: lfe === 1 });
      wasm.worker_sent();
    } else if (code === 3) {
      send({ t: 'forget', n: record[0] });
    } else if (code === 4) {
      console.info(`audio: buffer ${record[0]} was not made: ${why()}`);
    } else if (code === 5) {
      send({ t: 'tune', tune: record[0], rears: record[1] });
      wasm.worker_music_sent();
    } else if (code === 6) {
      const words = new Uint32Array(memory.buffer, record[0], record[1]).slice();
      send({ t: 'streams', words }, [words.buffer]);
      wasm.worker_music_sent();
    } else if (code === 7) {
      console.info(`audio: ${why()}`);
    } else if (code === 8) {
      const [tune, more, at, len] = record;
      const data = new Float32Array(memory.buffer, at, len).slice();
      send({ t: 'batch', tune, more, data }, [data.buffer]);
      wasm.worker_music_sent();
    } else if (code === 9) {
      const late = new Float32Array(memory.buffer, wasm.worker_record(), 3)[2];
      postMessage({ t: 'started', slot: record[0], piece: record[1], late });
      wasm.worker_music_sent();
    }
  }
  schedule();
}
