<script lang="ts">
  import { onDestroy } from 'svelte';
  import { load, stopLoad, type LoadPart, type LoadResult, type LoadStep, type Statement } from './core';
  import Dialog from './Dialog.svelte';
  import InfoBar from './InfoBar.svelte';
  import { LOST, type Measurement } from './measurement.svelte';
  import { ms, t } from './text.svelte';
  import { look } from './look.svelte';
  import { tools } from './tools.svelte';

  let { measurement }: { measurement: Measurement | null } = $props();

  const PARTS: LoadPart[] = ['idle', 'down', 'up'];
  /** Seconds the whole test takes, for the time axis. */
  const LENGTH = 25;
  const HEIGHT = 130;
  const LEFT = 44;

  let running = $state(false);
  let part = $state<LoadPart | null>(null);
  let pings = $state.raw<[number, number][]>([]);
  let begins = $state.raw<Partial<Record<LoadPart, number>>>({});
  let speeds = $state.raw<Partial<Record<LoadPart, number>>>({});
  let result = $state.raw<LoadResult | null>(null);
  let problem = $state.raw<Statement | null>(null);

  function follow(step: LoadStep) {
    if (part !== step.part) {
      begins = { ...begins, [step.part]: step.pings[0]?.[0] ?? pings.at(-1)?.[0] ?? 0 };
      part = step.part;
    }
    if (step.pings.length) pings = [...pings, ...step.pings];
    // The display would otherwise jump too much to be read.
    if (step.speed !== null) speeds = { ...speeds, [step.part]: (speeds[step.part] ?? step.speed) * 0.7 + step.speed * 0.3 };
  }

  async function begin() {
    [running, part, pings, begins, speeds, result, problem] = [true, null, [], {}, {}, null, null];
    try {
      result = await load(measurement?.info?.id ?? null, follow);
    } catch (error) {
      if (error !== 'stopped') problem = { level: 'warn', title: t.noResult, text: t.loadTroubles[String(error)] ?? t.loadTroubles.failed };
    }
    running = false;
  }
  onDestroy(() => running && void stopLoad());

  /** While it is running, the middle of what has arrived so far. */
  function ping(of: LoadPart) {
    if (result) return result[of].ping;
    const from = begins[of];
    if (from === undefined) return null;
    const next = PARTS[PARTS.indexOf(of) + 1];
    const times = pings.filter(([at, value]) => at >= from && at < (begins[next] ?? Infinity) && value !== LOST).map(([, value]) => value);
    return times.sort((a, b) => a - b)[Math.floor(times.length / 2)] ?? null;
  }
  const speed = (of: LoadPart) => (result ? result[of].speed : (speeds[of] ?? null));
  const fast = (value: number) => (value < 10 ? ms(value) : String(Math.round(value)));

  let width = $state(0);
  let canvas = $state<HTMLCanvasElement>();
  $effect(() => {
    void look.revision;
    if (!canvas || !width) return;
    const scale = devicePixelRatio;
    canvas.width = Math.round(width * scale);
    canvas.height = HEIGHT * scale;
    const c = canvas.getContext('2d')!;
    c.scale(scale, scale);
    const style = getComputedStyle(canvas);
    const color = (name: string) => style.getPropertyValue(name);
    const ground = HEIGHT - 20;
    const end = running ? Math.max(LENGTH, pings.at(-1)?.[0] ?? 0) : (pings.at(-1)?.[0] ?? LENGTH);
    const highest = Math.max(20, ...pings.map(([, value]) => value)) * 1.08;
    const x = (at: number) => LEFT + (at / end) * (width - LEFT);
    const y = (value: number) => ground - (value / highest) * (ground - 4);

    c.font = `12px ${style.fontFamily}`;
    PARTS.forEach((of, i) => {
      const from = begins[of];
      if (from === undefined) return;
      const to = begins[PARTS[i + 1]] ?? pings.at(-1)?.[0] ?? from;
      if (of !== 'idle') {
        c.fillStyle = color('--subtle');
        c.fillRect(x(from), 0, x(to) - x(from), ground);
      }
      c.fillStyle = color('--text-tertiary');
      c.textAlign = 'left';
      c.fillText(t.loadParts[of], x(from) + 4, HEIGHT - 4);
    });
    const unit = [5, 10, 20, 50, 100, 200, 500, 1000].find((unit) => highest / unit <= 4) ?? 2000;
    c.textAlign = 'right';
    for (let value = 0; value <= highest; value += unit) {
      c.fillStyle = color('--divider');
      c.fillRect(LEFT, Math.round(y(value)), width - LEFT, 1);
      c.fillStyle = color('--text-tertiary');
      c.fillText(value ? String(value) : '0 ms', LEFT - 8, y(value) + 4);
    }
    c.fillStyle = color('--chart-loss');
    for (const [at, value] of pings) if (value === LOST) c.fillRect(x(at) - 0.5, 2, 1.5, ground - 2);
    c.strokeStyle = color('--chart-line');
    c.lineWidth = 2;
    c.lineJoin = 'round';
    c.beginPath();
    for (const [at, value] of pings) if (value !== LOST) c.lineTo(x(at), y(value));
    c.stroke();
  });
</script>

<Dialog title={t.loadTest} onclose={() => (tools.load = null)}>
  {#if problem}
    <InfoBar statement={problem} />
  {:else if result}
    <InfoBar statement={result.statement} />
  {/if}
  {#if running || result}
    <div class="parts">
      {#each PARTS as of (of)}
        <div class={{ active: running && part === of }}>
          <span class="small-text">{t.loadParts[of]}</span>
          <b>{ping(of) === null ? '–' : `${ms(ping(of))} ms`}</b>
          <span class="small-text">{speed(of) === null ? '' : `${fast(speed(of)!)} Mbit/s`}&nbsp;</span>
        </div>
      {/each}
    </div>
    <div class="chart" style="height:{HEIGHT}px" bind:clientWidth={width}><canvas bind:this={canvas} style="width:{width}px;height:{HEIGHT}px" aria-hidden="true"></canvas></div>
  {:else if !problem}
    <p>{t.loadWhy}</p>
    <p class="secondary">{t.loadPrivacy}</p>
  {/if}
  {#snippet buttons()}
    {#if running}
      <button class="button" onclick={stopLoad}>{t.cancel}</button>
    {:else}
      <button class="button primary" onclick={begin}>{result || problem ? t.again : t.start}</button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .secondary {
    color: var(--text-secondary);
  }

  .parts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
    font-variant-numeric: tabular-nums;
  }

  .parts div {
    padding: 10px 14px;
    border: 1px solid transparent;
    border-radius: var(--radius-card);
    background: var(--subtle);
  }

  .parts .active {
    border-color: var(--accent);
  }

  .parts b,
  .parts span {
    display: block;
  }

  .parts b {
    font-size: 20px;
    font-weight: 600;
    line-height: 28px;
  }

  canvas {
    display: block;
  }
</style>
