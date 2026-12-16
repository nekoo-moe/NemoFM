export interface Tick {
  instance: string;
  seq: number;
  pos: number;
  playing: boolean;
  rate: number;
  latency: number;
  levels: number[];
  mono: number;
}
export class Timeline {
  tick?: Tick;
  rtt = 0;
  at = 0;
  base = 0;
  read(t: number) {
    return (
      this.base +
      (this.tick?.playing
        ? Math.min(0.32, (t - this.at) / 1000) * this.tick.rate
        : 0)
    );
  }
  accept(next: Tick, t: number) {
    const prev = this.tick;
    if (prev && next.seq <= prev.seq) return false;
    const target = next.pos + (next.playing ? this.rtt / 2000 : 0);
    const diff = target - this.read(t);
    this.base =
      prev?.instance === next.instance &&
      prev.playing &&
      next.playing &&
      Math.abs(diff) < 0.065
        ? target - diff * 0.65
        : target;
    this.at = t;
    this.tick = next;
    return true;
  }
}
export const displayTime = (s: number) =>
  [Math.floor(s / 60), Math.floor(s % 60)]
    .map((n) => String(n).padStart(2, "0"))
    .join(":");
