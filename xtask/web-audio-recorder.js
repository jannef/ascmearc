// The web audio smoke test's recorder (`xtask/web-audio-test.html`; not part of the site): an
// AudioWorkletProcessor that, once armed, keeps its input from the first frame that is not
// silent until it has `frames` frames, then posts them, interleaved. The mixer's node feeds it,
// so what it keeps is what the mixer wrote, whatever the page's thread does meanwhile.
class Recorder extends AudioWorkletProcessor {
  constructor(options) {
    super();
    const o = options.processorOptions;
    this.channels = o.channels;
    this.want = o.frames;
    this.data = new Float32Array(o.frames * o.channels);
    this.count = 0;
    this.armed = false;
    this.started = false;
    this.port.onmessage = () => { this.armed = true; };
  }

  process(inputs) {
    const input = inputs[0];
    if (!this.armed || this.count >= this.want || input.length === 0) return true;
    for (let i = 0; i < input[0].length && this.count < this.want; i++) {
      if (!this.started) {
        let heard = false;
        for (let c = 0; c < this.channels; c++) if (input[c][i] !== 0) heard = true;
        if (!heard) continue;
        this.started = true;
      }
      for (let c = 0; c < this.channels; c++) this.data[this.count * this.channels + c] = input[c][i];
      this.count++;
    }
    if (this.count >= this.want) this.port.postMessage(this.data, [this.data.buffer]);
    return true;
  }
}

registerProcessor('ascmearc-test-recorder', Recorder);
