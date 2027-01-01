<script lang="ts">
  import { onMount } from 'svelte';
  import { knock, type Door } from './core';
  import Dialog from './Dialog.svelte';
  import Ring from './Ring.svelte';
  import { ms, t } from './text.svelte';
  import { tools } from './tools.svelte';

  const COMMON = [443, 80, 22, 3389, 25565];
  const MOST = 16;

  let { target }: { target: { host: string; v6: boolean } } = $props();

  // svelte-ignore state_referenced_locally
  let host = $state(target.host);
  let typed = $state('');
  let problem = $state('');
  let results = $state<{ key: string; host: string; port: number; door: Door | null }[]>([]);
  let fields = $state<HTMLElement>();
  onMount(() => fields?.querySelectorAll('input')[host ? 1 : 0].focus());

  function read() {
    const ports = typed.split(/[\s,;]+/).filter(Boolean).map(Number);
    return ports.length && ports.every((port) => Number.isInteger(port) && port > 0 && port < 65536) ? [...new Set(ports)].slice(0, MOST) : null;
  }

  async function test(ports: number[] | null) {
    problem = '';
    if (!host.trim()) return void fields?.querySelector('input')?.focus();
    if (!ports) return void (problem = t.portInvalid);
    const asked = host.trim();
    const keys = ports.map((port) => `${asked} ${port}`);
    // A repeated test replaces the older result.
    results = [...ports.map((port, i) => ({ key: keys[i], host: asked, port, door: null })), ...results.filter(({ key }) => !keys.includes(key))];
    try {
      const doors = await knock(asked, target.v6, ports);
      results = results.map((result) => (keys.includes(result.key) ? { ...result, door: doors.find(({ port }) => port === result.port) ?? null } : result));
    } catch (error) {
      results = results.filter(({ key }) => !keys.includes(key));
      problem = t.troubles[error === 'input' ? 'input' : 'name'].join('. ');
    }
  }

  const CONDITION = { open: 'is-good', closed: 'is-bad', silent: 'is-warn' };
</script>

<Dialog title={t.ports} onclose={() => (tools.ports = null)}>
  <p>{t.portsWhy}</p>
  <form bind:this={fields} onsubmit={(event) => (event.preventDefault(), void test(read()))}>
    <label class="wide"><span class="small-text">{t.target}</span><input class="input" bind:value={host} placeholder={t.example} spellcheck="false" autocomplete="off" /></label>
    <label><span class="small-text">{t.port}</span><input class="input" bind:value={typed} placeholder={t.portExample} spellcheck="false" autocomplete="off" /></label>
    <button class="button primary">{t.test}</button>
  </form>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="common">
    {#each COMMON as port (port)}<button class="button" onclick={() => test([port])}>{port} <span class="small-text">{t.services[port]}</span></button>{/each}
  </div>
  {#if results.length}
    <ul>
      {#each results as { key, host, port, door } (key)}
        <li class={door ? CONDITION[door.state] : ''}>
          {#if door}<span class="dot"></span>{:else}<Ring />{/if}
          <span class="grow"><b>{host}, {port}</b>{#if t.services[port]}<span class="small-text">{t.services[port]}</span>{/if}</span>
          {#if door}<span class="result">{t.doors[door.state][0]}{#if door.time !== null}, {ms(door.time)} ms{/if}</span>{/if}
          {#if door && t.doors[door.state][1]}<p class="small-text">{t.doors[door.state][1]}</p>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</Dialog>

<style>
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space);
  }

  label {
    display: grid;
    flex: 1 1 150px;
    gap: 4px;
  }

  .wide {
    flex-grow: 2;
  }

  .problem {
    color: var(--bad);
  }

  .common {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  ul {
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 12px;
    padding: 9px 0;
    border-top: 1px solid var(--divider);
  }

  li b {
    margin-right: 8px;
    font-weight: 600;
  }

  li p {
    flex-basis: 100%;
    padding-left: 20px;
  }

  .result {
    font-variant-numeric: tabular-nums;
  }
</style>
