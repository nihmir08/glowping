<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { atlas, fetchAtlas, locate, visit, type Atlas, type Found } from './core';
  import { look } from './look.svelte';
  import type { Measurement } from './measurement.svelte';
  import { followPackets, Journey } from './packets.svelte';
  import { brokenFrom, isWorldwide, known, stationName } from './stations';
  import { country, kilometers, month, ms, t } from './text.svelte';
  import { kilometersBetween, project, world, type World } from './world';

  /** The way to the target: on a map, and next to it step by step. */
  let { measurement }: { measurement: Measurement } = $props();

  let data = $state.raw<Atlas | null>(null);
  let share = $state<number | null>(null);
  let problem = $state('');
  let earth = $state.raw<World | null>(null);
  onMount(async () => {
    data = await atlas();
    earth = await world();
  });

  /** Names of stations tell most places. Data about the rest is only fetched if the user wants that. */
  async function fetchData() {
    [problem, share] = ['', 0];
    try {
      await fetchAtlas((now) => (share = now));
      data = await atlas();
    } catch (error) {
      problem = t.mapTroubles[String(error)] ?? t.mapTroubles.failed;
    }
    share = null;
  }

  // ------------------------------------------------------------------ The way, step by step
  const view = $derived(measurement.view);
  // Asked again only when a station or a name is new, or a best time has changed a lot.
  const question = $derived(
    JSON.stringify(view?.rows.map(({ ip, best, target }) => ({ ip, name: (ip && view.names[ip]) || (target ? measurement.host : null), best: best === null ? null : Math.ceil(best * 2) / 2 })) ?? []),
  );
  let found = $state.raw<(Found | null)[]>([]);
  $effect(() => {
    void data?.created;
    const asked = question;
    void locate(JSON.parse(asked)).then((answer) => asked === question && (found = answer));
  });

  interface Stop {
    nr: number;
    site: Found;
    /** Indexes of the stations here. */
    rows: number[];
    /** From the stop before. */
    km: number;
    /** Stations on the way from the stop before that nobody knows a place for. */
    lost: number[];
  }

  const CLOSE = 40;
  const stops = $derived.by(() => {
    const all: Stop[] = [];
    let lost: number[] = [];
    found.forEach((site, i) => {
      const row = view?.rows[i];
      if (!row) return;
      if (!site) return void (row.received && lost.push(i));
      const last = all.at(-1);
      const km = last ? kilometersBetween(last.site, site) : 0;
      if (last && km < CLOSE) {
        last.rows.push(i);
        // A name that is certain beats one from the database.
        if (last.site.source === 'database' && site.source !== 'database') last.site = site;
      } else {
        all.push({ nr: all.length + 1, site, rows: [i], km, lost });
      }
      lost = [];
    });
    return { all, rest: lost };
  });
  const way = $derived(stops.all);
  const broken = $derived(brokenFrom(measurement));
  const isBroken = (stop: Stop) => stop.rows.some((i) => i >= broken);
  /** Average of the quickest station there, or `null` if none has answered. */
  const quickest = (rows: number[]) => rows.reduce<number | null>((least, i) => Math.min(least ?? Infinity, view?.rows[i]?.average ?? Infinity), null);
  const pace = (rows: number[]) => (Number.isFinite(quickest(rows)) ? quickest(rows) : null);
  const networks = (rows: number[]) => [...new Set(rows.map((i) => view?.stations[i]?.network).filter(Boolean))].join(', ');
  const numbers = (rows: number[]) => {
    const all = rows.map((i) => view?.rows[i]?.nr).filter((nr) => nr !== null && nr !== undefined);
    return all.length > 1 ? `${all[0]}–${all.at(-1)}` : String(all[0] ?? '');
  };
  const total = $derived(way.reduce((sum, { km }) => sum + km, 0));

  /** Where the target itself is, and the network that makes it seem so close. */
  const arrival = $derived.by(() => {
    const last = (view?.rows.length ?? 0) - 1;
    const stop = way.at(-1);
    if (!view || !view.rows[last]?.target || view.rows[last].best === null || !stop?.rows.includes(last)) return null;
    const worldwide = isWorldwide(view.rows[last], view.stations[last]) ? view.stations[last].network : null;
    return { city: stop.site.city, worldwide };
  });

  /** The same city can be visited several times; on the map it is one dot. */
  const places = $derived.by(() => {
    const all: { stop: Stop; x: number; y: number; visits: Stop[] }[] = [];
    let before: number | null = null;
    for (const stop of way) {
      let [x, y] = project(stop.site.longitude, stop.site.latitude);
      // The shorter way around the earth may lead over the edge of the map, as from America to Japan.
      if (before !== null) x += Math.round(before - x);
      before = x;
      const known = all.find((place) => Math.abs(place.x - x) < 0.5 && kilometersBetween(place.stop.site, stop.site) < CLOSE);
      if (known) known.visits.push(stop);
      else all.push({ stop, x, y, visits: [stop] });
    }
    return all;
  });
  const placeOf = (stop: Stop) => places.find(({ visits }) => visits.includes(stop))!;

  // ------------------------------------------------------------------ The part of the world that is visible
  let width = $state(0);
  let height = $state(0);
  /** Middle of the picture and pixels per width of the world; `null` shows the whole way. */
  let chosen = $state.raw<{ x: number; y: number; scale: number } | null>(null);
  /** Closer than this the outlines become coarse. */
  const MOST = 60_000;

  const fitting = $derived.by(() => {
    if (!places.length || !width) return { x: 0.5, y: 0.38, scale: Math.max(width, 1) };
    const [xs, ys] = [places.map(({ x }) => x), places.map(({ y }) => y)];
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    // At least a few countries around it, otherwise nobody knows where that is.
    const scale = Math.min((width - 180) / Math.max(right - left, 0.022), (height - 170) / Math.max(bottom - top, 0.016));
    return { x: (left + right) / 2, y: (top + bottom) / 2, scale: Math.max(width, Math.min(MOST, scale)) };
  });
  const seen = $derived(chosen ?? fitting);
  const onScreen = (x: number, y: number): [number, number] => [(x - seen.x) * seen.scale + width / 2, (y - seen.y) * seen.scale + height / 2];

  /** Half the width of a dot with its numbers. */
  const halves = $derived(places.map(({ visits }) => 15 + (visits.length - 1) * 9));
  /** Where the dots are drawn. Neighboring cities make room for each other, otherwise nobody sees the way from above. */
  const dots = $derived.by(() => {
    const all = places.map(({ x, y }) => onScreen(x, y));
    for (let round = 0; round < 12; round++) {
      for (let i = 0; i < all.length; i++) {
        for (let j = i + 1; j < all.length; j++) {
          const [a, b] = [all[i], all[j]];
          const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
          const distance = Math.hypot(dx, dy);
          const missing = halves[i] + halves[j] + 6 - distance;
          if (missing <= 0) continue;
          const [x, y] = distance ? [(dx / distance) * (missing / 2), (dy / distance) * (missing / 2)] : [missing / 2, 0];
          [all[i], all[j]] = [[a[0] - x, a[1] - y], [b[0] + x, b[1] + y]];
        }
      }
    }
    return all;
  });

  type Part = typeof fitting;
  const calm = matchMedia('(prefers-reduced-motion: reduce)');
  /** Where the picture is gliding to; `null` while it stands still. */
  let aim: Part | null = null;
  let frame = 0;
  onDestroy(() => cancelAnimationFrame(frame));

  /** Glides there instead of jumping. `whole`: to the whole way, which the picture follows from then on. */
  function glide(to: Part, whole = false) {
    cancelAnimationFrame(frame);
    aim = to;
    let before = performance.now();
    const step = (now: number) => {
      const from = seen;
      const share = calm.matches ? 1 : 1 - Math.exp(-Math.max(0, now - before) / 55);
      before = now;
      const scale = Math.exp(Math.log(from.scale) + Math.log(to.scale / from.scale) * share);
      // The middle has to move in step with the scale, so that the place under the mouse stays where it is.
      const [near, far] = [1 / from.scale, 1 / to.scale];
      const move = Math.abs(far / near - 1) < 1e-4 ? share : (1 / scale - near) / (far - near);
      const [x, y] = [from.x + (to.x - from.x) * move, from.y + (to.y - from.y) * move];
      const there = Math.abs(scale / to.scale - 1) < 0.001 && Math.hypot(x - to.x, y - to.y) * to.scale < 0.3;
      chosen = there ? (whole ? null : to) : { scale, x, y };
      if (there) aim = null;
      else frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  }

  function zoom(factor: number, atX = width / 2, atY = height / 2) {
    const scale = Math.max(width * 0.9, Math.min(MOST, (aim ?? seen).scale * factor));
    // What is under the mouse stays there.
    const [x, y] = [seen.x + (atX - width / 2) / seen.scale, seen.y + (atY - height / 2) / seen.scale];
    glide({ scale, x: x - (atX - width / 2) / scale, y: y - (atY - height / 2) / scale });
  }
  function onwheel(event: WheelEvent) {
    event.preventDefault();
    const box = canvas!.getBoundingClientRect();
    zoom(Math.exp(-event.deltaY / 400), event.clientX - box.left, event.clientY - box.top);
  }
  function onpointermove(event: PointerEvent) {
    if (event.buttons !== 1) return;
    (event.currentTarget as Element).setPointerCapture(event.pointerId);
    cancelAnimationFrame(frame);
    aim = null;
    chosen = { ...seen, x: seen.x - event.movementX / seen.scale, y: Math.max(0, Math.min(1, seen.y - event.movementY / seen.scale)) };
  }

  // ------------------------------------------------------------------ Lines between the stops
  interface Leg {
    to: Stop;
    from: [number, number];
    by: [number, number];
    end: [number, number];
  }
  const legs = $derived(
    way.slice(1).map((to, i): Leg => {
      const [a, b] = [placeOf(way[i]), placeOf(to)];
      const [from, end] = [dots[places.indexOf(a)], dots[places.indexOf(b)]];
      // Always bent to the left of the direction of travel: that way there and back are two different lines.
      const again = way.slice(1, i + 1).filter((stop, n) => placeOf(way[n]) === a && placeOf(stop) === b).length;
      const bend = 0.17 + again * 0.13;
      const [dx, dy] = [end[0] - from[0], end[1] - from[1]];
      return { to, from, by: [(from[0] + end[0]) / 2 + dy * bend, (from[1] + end[1]) / 2 - dx * bend], end };
    }),
  );
  const along = ({ from, by, end }: Leg, share: number): [number, number] => {
    const [p, q, r] = [(1 - share) ** 2, 2 * share * (1 - share), share ** 2];
    return [p * from[0] + q * by[0] + r * end[0], p * from[1] + q * by[1] + r * end[1]];
  };

  /** The stop that is explained further, or the one under the mouse. */
  let opened = $state<number | null>(null);
  let pointed = $state<number | null>(null);
  const marked = $derived(pointed ?? opened);

  /** Labels next to their dots: to the right, or wherever there is still room. */
  const labels = $derived.by(() => {
    // No label may cover a dot, and none should lie on a line.
    const line = legs.flatMap((leg) => Array.from({ length: 40 }, (_, n) => along(leg, n / 39)));
    const taken = dots.map(([x, y], i): [number, number, number, number] => [x - halves[i], y - 15, x + halves[i], y + 15]);
    return places.map((place, i) => {
      const [x, y] = dots[i];
      const [w, h] = [place.stop.site.city.length * 8 + 14, 22];
      const sides: [number, number][] = [[x + halves[i] + 5, y - h / 2], [x - halves[i] - 5 - w, y - h / 2], [x - w / 2, y - 18 - h], [x - w / 2, y + 18], [x - 4, y - 18 - h], [x - 4, y + 18], [x + 4 - w, y + 18], [x + 4 - w, y - 18 - h]];
      const free = ([left, top]: [number, number]) => left > 4 && top > 4 && left + w < width - 48 && top + h < height - 4 && !taken.some(([l, t, r, b]) => left < r && left + w > l && top < b && top + h > t);
      const clear = ([left, top]: [number, number]) => !line.some(([px, py]) => px > left - 2 && px < left + w + 2 && py > top && py < top + h);
      const at = sides.find((side) => free(side) && clear(side)) ?? sides.find(free) ?? null;
      if (at) taken.push([at[0], at[1], at[0] + w, at[1] + h]);
      return { place, x, y, at, width: w };
    });
  });
  const visible = (x: number, y: number) => x > -20 && y > -20 && x < width + 20 && y < height + 20;

  let canvas = $state<HTMLCanvasElement>();
  $effect(() => {
    void look.revision;
    if (!canvas || !earth || !width || !height) return;
    const density = devicePixelRatio;
    const [wide, high] = [Math.round(width * density), Math.round(height * density)];
    // Setting the size costs time even if it stays the same.
    if (canvas.width !== wide || canvas.height !== high) [canvas.width, canvas.height] = [wide, high];
    const c = canvas.getContext('2d')!;
    const style = getComputedStyle(canvas);
    const color = (name: string) => style.getPropertyValue(name);
    c.setTransform(density, 0, 0, density, 0, 0);
    // The sea may be see-through: nothing of the last picture must stay.
    c.clearRect(0, 0, width, height);
    c.fillStyle = color('--map-sea');
    c.fillRect(0, 0, width, height);
    // The world repeats to both sides.
    const half = width / 2 / seen.scale;
    const copies: number[] = [];
    // One more to the left: some countries reach beyond the right edge of their copy.
    for (let copy = Math.floor(seen.x - half) - 1; copy <= Math.floor(seen.x + half); copy++) copies.push(copy);
    for (const copy of copies) {
      c.save();
      c.translate(width / 2 + (copy - seen.x) * seen.scale, height / 2 - seen.y * seen.scale);
      c.scale(seen.scale, seen.scale);
      c.fillStyle = color('--map-land');
      c.fill(earth.land, 'evenodd');
      c.strokeStyle = color('--map-border');
      c.lineWidth = 1 / seen.scale;
      c.stroke(earth.borders);
      c.restore();
    }

    // Countries that are large enough on the picture carry their name.
    c.font = `11px ${style.fontFamily}`;
    c.textAlign = 'center';
    c.fillStyle = color('--map-text');
    c.letterSpacing = '1.5px';
    for (const { code, x, y, width: size } of copies.slice(1).flatMap((copy) => earth!.names.map((name) => ({ ...name, x: name.x + copy })))) {
      const [left, top] = onScreen(x, y);
      if (left < -50 || top < 0 || left > width + 50 || top > height) continue;
      const name = country(code).toUpperCase();
      const half = c.measureText(name).width / 2;
      const covered = labels.some(({ x, y, at, width: full }) => [[x - 24, y, 48], ...(at ? [[at[0], at[1] + 11, full]] : [])].some(([l, middle, w]) => left - half < l + w && left + half > l && Math.abs(top - middle) < 20));
      if (half * 2 < size * seen.scale * 0.8 && !covered) c.fillText(name, left, top);
    }
    c.letterSpacing = '0px';

    c.lineCap = 'round';
    for (const leg of legs) {
      const main = color(isBroken(leg.to) ? '--bad' : '--chart-line');
      const faint = marked !== null && marked !== leg.to.nr;
      c.globalAlpha = faint ? 0.35 : 1;
      c.strokeStyle = main;
      c.lineWidth = marked === leg.to.nr ? 4 : 2.5;
      c.setLineDash(leg.to.site.source === 'database' ? [2, 7] : []);
      c.beginPath();
      c.moveTo(...leg.from);
      c.quadraticCurveTo(...leg.by, ...leg.end);
      c.stroke();
      c.setLineDash([]);
      // Arrows show the direction, on long lines more than one.
      const length = Math.hypot(leg.end[0] - leg.from[0], leg.end[1] - leg.from[1]);
      const arrows = Math.max(1, Math.min(4, Math.floor(length / 190)));
      c.fillStyle = main;
      for (let n = 1; length > 46 && n <= arrows; n++) {
        const at = n / (arrows + 1);
        const [[x, y], [nextX, nextY]] = [along(leg, at), along(leg, at + 0.01)];
        c.save();
        c.translate(x, y);
        c.rotate(Math.atan2(nextY - y, nextX - x));
        c.beginPath();
        c.moveTo(9, 0);
        c.lineTo(-5, -6.5);
        c.lineTo(-2, 0);
        c.lineTo(-5, 6.5);
        c.fill();
        c.restore();
      }
      c.globalAlpha = 1;
    }
  });

  // ------------------------------------------------------------------ Packets travel along the way
  let arriving = $state<HTMLElement>();
  let lost = $state<HTMLElement>();
  const journey = new Journey();
  /** Every single one would keep the picture moving all the time. Lost ones are always shown. */
  const EVERY = 3;
  let turn = 0;
  followPackets(() => measurement, (isLost) => {
    if (!isLost && turn++ % EVERY) return;
    const dot = isLost ? lost : arriving;
    const end = isLost ? legs.findIndex(({ to }) => isBroken(to)) + 1 || legs.length : legs.length;
    if (!dot || !legs.length) return;
    journey.start(dot, 600 + 260 * end, (share) => {
      const at = Math.min(end - 0.0001, (share / 0.94) * end);
      const leg = legs[Math.floor(at)];
      // The way may have become shorter meanwhile.
      if (!leg) return { transform: 'translate(0px, 0px) scale(1)', opacity: 0 };
      const [x, y] = along(leg, at % 1);
      const fading = Math.max(0, (share - 0.94) / 0.06);
      return { transform: `translate(${x}px, ${y}px) scale(${isLost ? 1 + fading * 1.6 : 1})`, opacity: 1 - fading };
    });
  });
  $effect(() => {
    if (legs.length) journey.refresh();
  });

  let list = $state<HTMLElement>();
  function open(nr: number, fromMap = false) {
    opened = opened === nr ? null : nr;
    if (fromMap && opened) list?.querySelector(`[data-stop="${nr}"]`)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }

  /** Newer data exists every month, but places do not move that fast. */
  const old = $derived(!!data?.created && Date.now() - data.created > 200 * 86_400_000);
  const unknown = $derived(way.reduce((sum, stop) => sum + stop.lost.length, stops.rest.length));
</script>

{#snippet stations(rows: number[])}
  <ul class="stations">
    {#each rows as i (i)}
      {const row = $derived(view?.rows[i])}
      {#if row && known(row)}
        <li><span>{row.nr ?? ''}</span><span class="grow" title={(row.ip && view?.names[row.ip]) || row.ip}>{stationName(measurement, row, view!.stations[i])}</span><span>{ms(row.average)} ms</span></li>
      {/if}
    {/each}
  </ul>
{/snippet}

{#snippet gap(rows: number[])}
  {#if rows.length}
    <li class="gap">
      <span class="rail"></span>
      <div><span class="small-text">{t.mapUnknown(rows.length)}</span>{@render stations(rows)}</div>
    </li>
  {/if}
{/snippet}

<div class="card frame">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="map" bind:clientWidth={width} bind:clientHeight={height} {onwheel} {onpointermove} ondblclick={() => glide(fitting, true)}>
    <canvas bind:this={canvas} style="width:{width}px;height:{height}px" aria-hidden="true"></canvas>
    <span class="packet" bind:this={arriving}></span>
    <span class="packet lost" bind:this={lost}></span>
    {#each labels as { place, x, y, at, width: full } (place.stop.nr)}
      {#if visible(x, y)}
        {const numbers = $derived(place.visits.map(({ nr }) => nr))}
        <button
          class={['stop', { broken: place.visits.some(isBroken), vague: place.stop.site.source === 'database', marked: marked !== null && numbers.includes(marked) }]}
          style="left:{x}px;top:{y}px"
          aria-label="{numbers.join(', ')}: {place.stop.site.city}"
          onpointerdown={(event) => event.stopPropagation()}
          onpointerenter={() => (pointed = numbers[0])}
          onpointerleave={() => (pointed = null)}
          onclick={() => open(numbers[0], true)}
        >{numbers.join(' · ')}</button>
        {#if at}<b class="label" style="left:{at[0]}px;top:{at[1]}px;width:{full}px;text-align:{at[0] + full < x ? 'right' : at[0] > x ? 'left' : 'center'}">{place.stop.site.city}</b>{/if}
      {/if}
    {/each}
    <div class="zoom">
      <button class="button" aria-label={t.zoomIn} title={t.zoomIn} onclick={() => zoom(1.6)}><span class="icon small">&#xE710;</span></button>
      <button class="button" aria-label={t.zoomOut} title={t.zoomOut} onclick={() => zoom(1 / 1.6)}><span class="icon small">&#xE738;</span></button>
      {#if chosen}<button class="button" aria-label={t.zoomFit} title={t.zoomFit} onclick={() => glide(fitting, true)}><span class="icon small">&#xE9A6;</span></button>{/if}
    </div>
  </div>

  <aside>
    <ol bind:this={list}>
      <li class="end">
        <span class="rail"><span class="icon" aria-hidden="true">&#xE7F8;</span></span>
        <b>{t.mapStart}</b>
      </li>
      {#each way as stop (stop.nr)}
        {@render gap(stop.lost)}
        {#if stop.nr > 1}
          {const more = $derived((pace(stop.rows) ?? 0) - (pace(way[stop.nr - 2].rows) ?? Infinity))}
          <li class={['leg', { broken: isBroken(stop) }]}>
            <span class="rail"></span>
            <span class="small-text">{kilometers(stop.km)}{#if more > 0.5}, +{ms(more)} ms{/if}</span>
          </li>
        {/if}
        <!-- The name is the button for keyboards; its click arrives here as well. -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <li
          class={['step', { broken: isBroken(stop), vague: stop.site.source === 'database', marked: marked === stop.nr }]}
          data-stop={stop.nr}
          onpointerenter={() => (pointed = stop.nr)}
          onpointerleave={() => (pointed = null)}
          onclick={() => open(stop.nr)}
        >
          <span class="rail"><span class="badge">{stop.nr}</span></span>
          <div>
            <button class="city" aria-expanded={opened === stop.nr}><b>{stop.site.city}</b><span class="number">{pace(stop.rows) === null ? '' : `${ms(pace(stop.rows))} ms`}</span></button>
            <span class="small-text">{[country(stop.site.country), networks(stop.rows)].filter(Boolean).join(', ')}</span>
            <span class="small-text">{numbers(stop.rows) ? t.mapStations(numbers(stop.rows), stop.rows.filter((i) => view?.rows[i].nr).length) : t.target}{#if stop.site.source === 'database'}<em title={t.mapVagueWhy}>{t.mapVague}</em>{/if}</span>
            {#if opened === stop.nr}{@render stations(stop.rows)}{/if}
          </div>
        </li>
      {/each}
      {@render gap(stops.rest)}
      <li class="end">
        <span class="rail"><span class="icon" aria-hidden="true">&#xE7C1;</span></span>
        <div>
          <b class="host">{measurement.host}</b>
          {#if arrival}
            <span class="small-text">{t.mapFrom(arrival.city)}</span>
            {#if arrival.worldwide}<p class="small-text why">{t.mapWorldwide(measurement.host, arrival.worldwide)}</p>{/if}
          {/if}
        </div>
      </li>
    </ol>
    <div class="notes small-text">
      {#if way.length > 1}<span>{t.mapTotal(kilometers(total))}</span>{/if}
      {#if problem}<span class="problem" role="alert">{problem}</span>{/if}
      {#if share !== null}
        <progress value={share} aria-label={t.mapFetch}></progress>
      {:else if data && !data.created && unknown}
        <button class="button" title={t.mapFetchWhy} onclick={fetchData}>{t.mapFetch}</button>
        <span>{t.mapFetchWhy}</span>
      {:else if data?.created}
        {#if old}<button class="link" onclick={fetchData}>{t.update}</button>{/if}
        <button class="link" onclick={() => visit('places')}>{t.mapSource(month(data.created))}</button>
      {/if}
    </div>
  </aside>
</div>

<style>
  .frame {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    container-type: size;
  }

  .map {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    touch-action: none;
  }

  canvas {
    position: absolute;
    inset: 0;
  }

  .stop,
  .badge {
    display: grid;
    place-items: center;
    min-width: 24px;
    height: 24px;
    padding: 0 7px 1px;
    border: 2px solid var(--chart-line);
    border-radius: 12px;
    background: var(--chart-line);
    color: var(--window-solid);
    font-size: 13px;
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
  }

  .stop {
    position: absolute;
    z-index: 1;
    box-shadow: 0 0 0 3px var(--window-solid);
    transform: translate(-50%, -50%);
  }

  .stop.marked {
    z-index: 2;
    transform: translate(-50%, -50%) scale(1.2);
  }

  .broken .badge,
  .stop.broken {
    border-color: var(--bad);
    background: var(--bad);
  }

  /* Not certain: outlined instead of filled. */
  .vague .badge,
  .stop.vague {
    border-style: dashed;
    background: var(--window-solid);
    color: var(--text);
  }

  .label {
    position: absolute;
    overflow: hidden;
    font-weight: 600;
    line-height: 22px;
    text-shadow: 0 0 3px var(--window-solid), 0 0 3px var(--window-solid), 0 0 6px var(--window-solid);
    white-space: nowrap;
    pointer-events: none;
  }

  .packet {
    position: absolute;
    top: -5px;
    left: -5px;
    width: 10px;
    height: 10px;
    border: 2px solid var(--window-solid);
    border-radius: 50%;
    background: var(--text);
    opacity: 0;
    pointer-events: none;
    will-change: transform, opacity;
  }

  .packet.lost {
    background: var(--chart-loss);
  }

  .zoom {
    position: absolute;
    top: 12px;
    right: 12px;
    display: grid;
    gap: 4px;
  }

  .zoom .button {
    justify-content: center;
    width: 32px;
    padding: 0;
    background: var(--flyout);
  }

  aside {
    display: flex;
    flex: 0 0 290px;
    flex-direction: column;
    border-left: 1px solid var(--divider);
    font-variant-numeric: tabular-nums;
  }

  ol {
    flex: 1;
    min-height: 0;
    padding: 12px 0;
    overflow: auto;
    list-style: none;
  }

  ol > li {
    position: relative;
    display: grid;
    grid-template-columns: 54px minmax(0, 1fr);
    padding-right: 16px;
  }

  /* The line down the list, in the color of the way it stands for. */
  .rail {
    position: relative;
    display: grid;
    justify-items: center;
  }

  .rail::before {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2.5px;
    background: var(--chart-line);
    content: '';
  }

  .broken > .rail::before {
    background: var(--bad);
  }

  .gap > .rail::before {
    width: 0;
    border-left: 2.5px dotted var(--text-tertiary);
    background: none;
  }

  .end:first-child > .rail::before {
    top: 50%;
  }

  .end:last-child > .rail::before {
    bottom: auto;
    height: 14px;
  }

  .end {
    align-items: center;
    min-height: 32px;
  }

  .end:last-child {
    align-items: start;
  }

  .end .host {
    display: block;
    line-height: 26px;
  }

  .why {
    margin: 6px 0 4px;
  }

  .end b {
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .end .icon {
    position: relative;
    padding: 5px;
    border-radius: 50%;
    background: var(--window-solid);
  }

  .step {
    padding-top: 7px;
    padding-bottom: 7px;
  }

  /* The line also runs through the distance around the text. */
  .step > .rail::before {
    top: -7px;
    bottom: -7px;
  }

  .step.marked,
  .step:hover {
    background: var(--subtle);
  }

  .badge {
    position: relative;
    align-self: start;
    min-width: 24px;
  }

  .city {
    display: flex;
    gap: 10px;
    width: 100%;
    line-height: 24px;
  }

  .city b {
    flex: 1;
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .step .small-text {
    display: block;
  }

  em {
    margin-left: 8px;
    color: var(--warn);
    font-style: normal;
  }

  .leg {
    min-height: 30px;
  }

  .leg .small-text {
    align-self: center;
  }

  .gap {
    min-height: 30px;
    padding-top: 6px;
    padding-bottom: 6px;
  }

  .gap > .rail::before {
    top: -6px;
    bottom: -6px;
  }

  .stations {
    padding: 4px 0 2px;
    color: var(--text-secondary);
    font-size: var(--font-size-small);
    list-style: none;
  }

  .stations li {
    display: flex;
    gap: 8px;
    line-height: 20px;
    white-space: nowrap;
  }

  .stations li span:first-child {
    width: 14px;
    color: var(--text-tertiary);
  }

  .stations .grow {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .notes {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 10px 16px;
    border-top: 1px solid var(--divider);
  }

  .notes:not(:has(*)) {
    display: none;
  }

  .notes .button {
    font-size: var(--font-size);
  }

  .problem {
    color: var(--bad);
  }

  @container (width < 720px) {
    aside {
      flex-basis: 230px;
    }

    ol > li {
      grid-template-columns: 44px minmax(0, 1fr);
      padding-right: 10px;
    }
  }

  /* Little room: everything scrolls together. */
  @container (height < 400px) {
    aside {
      overflow: auto;
    }

    ol {
      flex: none;
      overflow: visible;
    }
  }
</style>
