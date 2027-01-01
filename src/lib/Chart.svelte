<script lang="ts">
  import { onDestroy } from 'svelte';
  import { hint } from './hint.svelte';
  import { look } from './look.svelte';
  import { HISTORY, LOST, type Shown } from './measurement.svelte';
  import { ago, ms, t } from './text.svelte';

  /** `cell` fits into the table, `tall` has axes, `fill` takes the height it gets, `mini` is for the small window. */
  const SIZES = {
    cell: { height: 24, least: 30, most: 150 },
    tall: { height: 104, least: 60, most: HISTORY },
    fill: { height: 0, least: 60, most: HISTORY },
    mini: { height: 0, least: 30, most: 60 },
  };
  /** Less room is left to the line alone. */
  const HEIGHT_FOR_AXES = 72;
  const ROOM_FOR_LABEL = 76;

  /** Response times of one row. */
  let { measurement, row, size = 'cell' }: { measurement: Shown; row: number; size?: keyof typeof SIZES } = $props();

  let width = $state(0);
  let room = $state(0);
  const height = $derived(SIZES[size].height || room);
  const axes = $derived((size === 'tall' || size === 'fill') && height >= HEIGHT_FOR_AXES);
  const left = $derived(axes ? 44 : 0);
  const bottom = $derived(axes ? 20 : 2);
  /** At first the few values spread out; later the oldest leave on the left. */
  const shown = $derived(Math.max(SIZES[size].least, Math.min(SIZES[size].most, measurement.view?.round ?? 0)));
  const step = $derived(Math.max(0.01, (width - 1 - left) / (shown - 1)));
  /** Smaller differences are not blown up: half a millisecond at the own router is not a mountain range. */
  const LEAST_SCALE = 10;

  let canvas: HTMLCanvasElement;
  let hovered = $state<number | null>(null);

  /** Response time `back` rounds before the current one. */
  function sample(back: number) {
    const round = (measurement.view?.round ?? 0) - back;
    return round < 1 ? NaN : (measurement.samples(row)?.[round % HISTORY] ?? NaN);
  }

  $effect(() => {
    void measurement.view;
    void look.revision;
    if (!width || !height) return;
    const scale = devicePixelRatio;
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    const c = canvas.getContext('2d')!;
    c.scale(scale, scale);
    const style = getComputedStyle(canvas);
    const color = (name: string) => style.getPropertyValue(name);

    let highest = LEAST_SCALE;
    for (let back = 0; back < shown; back++) highest = Math.max(highest, sample(back) || 0);
    if (axes) highest *= 1.08;
    const ground = height - bottom;
    const x = (back: number) => width - 1 - back * step;
    const y = (value: number) => ground - (value / highest) * (ground - 4);

    if (axes) {
      c.font = `12px ${style.fontFamily}`;
      c.lineWidth = 1;
      const unit = [2, 5, 10, 20, 50, 100, 200, 500, 1000].find((unit) => highest / unit <= 4) ?? 2000;
      c.textAlign = 'right';
      for (let value = 0; value <= highest; value += unit) {
        c.fillStyle = color('--divider');
        c.fillRect(left, Math.round(y(value)), width - left, 1);
        c.fillStyle = color('--text-tertiary');
        c.fillText(value ? String(value) : '0 ms', left - 8, y(value) + 4);
      }
      let gap = shown <= 90 ? 15 : shown <= 180 ? 30 : 60;
      while (gap * step < ROOM_FOR_LABEL) gap *= 2;
      for (let back = 0; back < shown; back += gap) {
        const label = ago(back, true);
        if (x(back) - left < c.measureText(label).width / 2 + 4 && back) break;
        c.textAlign = back ? 'center' : 'right';
        c.fillText(label, x(back), height - 4);
      }
    }

    c.fillStyle = color('--chart-loss');
    c.strokeStyle = color('--chart-line');
    c.lineWidth = height > 40 ? 2 : 1.5;
    c.lineJoin = 'round';
    c.beginPath();
    let drawing = false;
    let last: [number, number] | null = null;
    for (let back = shown - 1; back >= 0; back--) {
      const value = sample(back);
      if (value === LOST) c.fillRect(x(back) - (axes ? 1 : 0.5), 2, axes ? 2 : 1.5, ground - 2);
      if (!(value >= 0)) continue;
      last = [x(back), y(value)];
      if (drawing) c.lineTo(...last);
      else c.moveTo(...last);
      drawing = true;
    }
    c.stroke();
    // At the very beginning a single value would not be a line yet.
    if (last && measurement.view!.round <= 2) {
      c.fillStyle = color('--chart-line');
      c.fillRect(last[0] - 1, last[1] - 1, 2, 2);
    }
    if (hovered !== null) {
      c.fillStyle = color('--text-secondary');
      c.fillRect(x(hovered), 0, 1, ground);
    }
  });

  function onmousemove(event: MouseEvent) {
    const box = canvas.getBoundingClientRect();
    hovered = Math.max(0, Math.min(shown - 1, Math.round((box.right - 1 - event.clientX) / step)));
    const value = sample(hovered);
    if (Number.isNaN(value)) hint.hide();
    else hint.show(`${value === LOST ? t.lost : `${ms(value)} ms`}, ${ago(hovered)}`, event.clientX, box.top);
  }

  // Without the mouse having left, e.g. when another page appears.
  onDestroy(() => hovered !== null && hint.hide());

  function onmouseleave() {
    hovered = null;
    hint.hide();
  }
</script>

<div class={size} bind:clientWidth={width} bind:clientHeight={room}>
  <canvas bind:this={canvas} style="width:{width}px;height:{height}px" {onmousemove} {onmouseleave} aria-hidden="true"></canvas>
</div>

<style>
  div {
    width: 100%;
    height: 100%;
    overflow: hidden;
  }

  .cell {
    width: 150px;
    height: 24px;
    margin-left: auto;
  }

  .tall {
    height: 104px;
  }

  /* These take the room they get. The canvas must not hold it open when it becomes less. */
  .fill,
  .mini {
    position: relative;
  }

  .fill canvas,
  .mini canvas {
    position: absolute;
  }

  /* There the whole window is a handle to move it. */
  .mini {
    pointer-events: none;
  }

  canvas {
    display: block;
  }
</style>
