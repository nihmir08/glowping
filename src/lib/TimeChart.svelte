<script lang="ts">
  import { onDestroy } from 'svelte';
  import { hint } from './hint.svelte';
  import { look } from './look.svelte';
  import { HISTORY, LOST, type PastMeasurement } from './measurement.svelte';
  import { ms, percent, t, time } from './text.svelte';

  /** The target over the whole measurement: every second if it was short, otherwise every minute. */
  let { measurement }: { measurement: PastMeasurement } = $props();

  interface Point {
    at: number;
    average: number | null;
    /** Share of lost packets, 0 to 1. */
    loss: number;
  }

  const HEIGHT = 120;
  const LEFT = 44;
  const GROUND = HEIGHT - 20;

  const points = $derived.by((): Point[] => {
    const { entry, view } = measurement;
    if (view.round > HISTORY) return view.minutes.map(({ at, average, sent, lost }) => ({ at: at + 30_000, average, loss: sent ? lost / sent : 0 }));
    const samples = measurement.samples(0);
    const found: Point[] = [];
    for (let round = 1; samples && round <= view.round; round++) {
      const value = samples[round % HISTORY];
      if (!Number.isNaN(value)) found.push({ at: entry.ended - (view.round - round) * 1000, average: value === LOST ? null : value, loss: value === LOST ? 1 : 0 });
    }
    return found;
  });
  const seconds = $derived(measurement.view.round <= HISTORY);

  let width = $state(0);
  let canvas: HTMLCanvasElement;
  let hovered = $state<number | null>(null);
  const from = $derived(Math.min(measurement.entry.began, points[0]?.at ?? Infinity));
  const to = $derived(Math.max(measurement.entry.ended, from + 10_000));
  const x = (at: number) => LEFT + ((at - from) / (to - from)) * (width - LEFT - 1);

  /** Distances between two labels on the time axis, in milliseconds. */
  const STEPS = [10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400].map((step) => step * 1000);

  $effect(() => {
    void look.revision;
    if (!width) return;
    const scale = devicePixelRatio;
    canvas.width = Math.round(width * scale);
    canvas.height = HEIGHT * scale;
    const c = canvas.getContext('2d')!;
    c.scale(scale, scale);
    const style = getComputedStyle(canvas);
    const color = (name: string) => style.getPropertyValue(name);
    const highest = Math.max(10, ...points.map(({ average }) => average ?? 0)) * 1.08;
    const y = (value: number) => GROUND - (value / highest) * (GROUND - 4);

    c.fillStyle = color('--bad-background');
    for (const event of measurement.view.events) c.fillRect(x(event.from), 0, Math.max(2, x(event.to) - x(event.from)), GROUND);

    c.font = `12px ${style.fontFamily}`;
    const unit = [2, 5, 10, 20, 50, 100, 200, 500, 1000].find((unit) => highest / unit <= 4) ?? 2000;
    c.textAlign = 'right';
    for (let value = 0; value <= highest; value += unit) {
      c.fillStyle = color('--divider');
      c.fillRect(LEFT, Math.round(y(value)), width - LEFT, 1);
      c.fillStyle = color('--text-tertiary');
      c.fillText(value ? String(value) : '0 ms', LEFT - 8, y(value) + 4);
    }
    const step = STEPS.find((step) => (to - from) / step <= width / 90) ?? STEPS.at(-1)!;
    // Labels at round times of the day, not of the measurement.
    const shift = new Date(from).getTimezoneOffset() * 60_000;
    c.textAlign = 'center';
    for (let at = Math.ceil((from - shift) / step) * step + shift; at <= to; at += step) {
      const label = step < 60_000 ? `${time(at)}:${String(new Date(at).getSeconds()).padStart(2, '0')}` : time(at);
      const half = c.measureText(label).width / 2;
      if (x(at) - half > LEFT && x(at) + half < width) c.fillText(label, x(at), HEIGHT - 4);
    }

    c.fillStyle = color('--chart-loss');
    for (const { at, loss } of points) {
      if (!loss) continue;
      // A minute with a single lost packet should not look like an outage.
      c.globalAlpha = Math.min(1, 0.3 + loss * 4);
      c.fillRect(x(at) - 1, 2, 2, GROUND - 2);
    }
    c.globalAlpha = 1;
    c.strokeStyle = color('--chart-line');
    c.lineWidth = 2;
    c.lineJoin = 'round';
    c.beginPath();
    let gap = true;
    for (const { at, average } of points) {
      if (average === null) {
        // Single lost packets do not interrupt the line, whole minutes without an answer do.
        gap ||= !seconds;
        continue;
      }
      if (gap) c.moveTo(x(at), y(average));
      else c.lineTo(x(at), y(average));
      gap = false;
    }
    c.stroke();
    if (hovered !== null && points[hovered]) {
      c.fillStyle = color('--text-secondary');
      c.fillRect(x(points[hovered].at), 0, 1, GROUND);
    }
  });

  function onmousemove(event: MouseEvent) {
    const box = canvas.getBoundingClientRect();
    const at = event.clientX - box.left;
    let best = 0;
    points.forEach((point, i) => Math.abs(x(point.at) - at) < Math.abs(x(points[best].at) - at) && (best = i));
    const point = points[best];
    if (!point) return;
    hovered = best;
    const moment = seconds ? `${time(point.at)}:${String(new Date(point.at).getSeconds()).padStart(2, '0')}` : time(point.at);
    const said = [point.average !== null && `${ms(point.average)} ms`, point.loss > 0 && (seconds ? t.lost : t.loss(percent(point.loss * 100)))].filter(Boolean).join(', ');
    hint.show(`${moment}: ${said}`, event.clientX, box.top + 20);
  }

  onDestroy(() => hovered !== null && hint.hide());

  function onmouseleave() {
    hovered = null;
    hint.hide();
  }
</script>

<div style="height:{HEIGHT}px" bind:clientWidth={width}>
  <canvas bind:this={canvas} style="width:{width}px;height:{HEIGHT}px" {onmousemove} {onmouseleave} aria-hidden="true"></canvas>
</div>

<style>
  div {
    overflow: hidden;
  }

  canvas {
    display: block;
  }
</style>
