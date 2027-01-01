<script lang="ts">
  import { onMount } from 'svelte';
  import { atlas, boot, care, messagesAllowed, openMessageSettings, openThemes, removeAtlas, speak, terminal, themes, tryDiscord, visit, wear, type Atlas, type Care, type Mode } from './core';
  import { month, setTexts, t } from './text.svelte';
  import Toggle from './Toggle.svelte';
  import { kept } from './kept.svelte';
  import { updates } from './updates.svelte';

  let webhook = $state(kept.care.discord);
  let said = $state<{ text: string; good: boolean } | null>(null);
  let sending = $state(false);

  // Checked again when coming back from the settings of Windows.
  let allowed = $state(true);
  const check = async () => (allowed = await messagesAllowed());
  onMount(() => void check());

  // New files may have been added meanwhile.
  const list = $derived(kept.themes);
  const refresh = async () => (kept.themes = await themes());
  onMount(() => void refresh());
  const fixed = $derived(list.find(({ id }) => id === kept.theme)?.mode ?? null);
  const own = $derived(list.filter((theme) => theme.own));

  function dress(theme: string, mode: Mode | null) {
    [kept.theme, kept.mode] = [theme, mode];
    void wear(theme, mode);
  }

  let places = $state.raw<Atlas | null>(null);
  onMount(async () => (places = await atlas()));
  async function removePlaces() {
    await removeAtlas();
    places = await atlas();
  }

  /** Returns whether it was accepted. */
  async function change(part: Partial<Care>) {
    const next = { ...kept.care, ...part };
    try {
      await care(next);
      kept.care = next;
      return true;
    } catch (error) {
      said = { text: t.discordTroubles[String(error)] ?? t.discordTroubles.failed, good: false };
      return false;
    }
  }

  async function saveWebhook() {
    said = null;
    webhook = webhook.trim();
    return webhook === kept.care.discord || change({ discord: webhook });
  }

  async function test() {
    if (!(await saveWebhook()) || !webhook) return;
    sending = true;
    try {
      await tryDiscord(webhook);
      said = { text: t.discordSent, good: true };
    } catch (error) {
      said = { text: t.discordTroubles[String(error)] ?? t.discordTroubles.failed, good: false };
    }
    sending = false;
  }

  /** What the search for a newer version has found. */
  let found = $state('');
  async function look() {
    found = '';
    try {
      if (await updates.look()) updates.open = true;
      else found = t.updateNone;
    } catch (error) {
      found = t.updateTroubles[String(error)] ?? t.updateTroubles.failed;
    }
  }

  async function choose(language: string | null) {
    kept.language = language;
    setTexts(await speak(language));
  }
</script>

{#snippet row(icon: string, title: string, text: string)}
  <span class="icon" aria-hidden="true">{icon}</span>
  <div class="words"><b>{title}</b>{#if text}<p class="small-text">{text}</p>{/if}</div>
{/snippet}

<svelte:window onfocus={() => (void check(), void refresh())} />

<div class="page">
  <div class="column">
    <h1>{t.settings}</h1>

    <h2>{t.appearance}</h2>
    <div class="card row">
      {@render row('\uE706', t.mode, fixed ? t.modeFixed : '')}
      <select aria-label={t.mode} disabled={!!fixed} value={fixed ?? kept.mode ?? ''} onchange={(event) => dress(kept.theme, (event.currentTarget.value || null) as Mode | null)}>
        <option value="">{t.likeWindows}</option>
        <option value="dark">{t.modes.dark}</option>
        <option value="light">{t.modes.light}</option>
      </select>
    </div>
    <div class="card row">
      {@render row('\uE771', t.theme, t.themeWhy)}
      <button class="button" onclick={openThemes}>{t.openFolder}</button>
      <select aria-label={t.theme} value={list.some(({ id }) => id === kept.theme) ? kept.theme : ''} onchange={(event) => dress(event.currentTarget.value, kept.mode)}>
        <option value="">{t.themeWindows}</option>
        {#each list.filter((theme) => !theme.own) as { id, name } (id)}<option value={id}>{name}</option>{/each}
        {#if own.length}
          <optgroup label={t.themesOwn}>{#each own as { id, name } (id)}<option value={id}>{name}</option>{/each}</optgroup>
        {/if}
      </select>
    </div>

    <h2>{t.background}</h2>
    <div class="card row">
      {@render row('\uE9F5', t.keepMeasuring, boot.icons ? t.keepMeasuringWhy : t.keepMeasuringAgain)}
      <Toggle label={t.keepMeasuring} checked={kept.care.background} onchange={(background) => void change({ background })} />
    </div>

    <h2>{t.onTrouble}</h2>
    <div class="card row">
      {@render row('\uEA8F', t.notify, t.notifyWhy)}
      <Toggle label={t.notify} checked={kept.care.notify} onchange={(notify) => void change({ notify })} />
      {#if kept.care.notify && !allowed}
        <div class="hint">
          <span class="icon" aria-hidden="true">&#xE7BA;</span>
          <p>{t.notifyOff}</p>
          <button class="button" onclick={openMessageSettings}>{t.openWindows}</button>
        </div>
      {/if}
    </div>
    <div class="card row">
      {@render row('\uE8BD', 'Discord', t.discordWhy)}
      <form onsubmit={(event) => (event.preventDefault(), void test())}>
        <input class="input" bind:value={webhook} onchange={saveWebhook} placeholder={t.webhook} aria-label={t.webhook} spellcheck="false" autocomplete="off" />
        <button class="button" disabled={sending || !webhook.trim()}>{t.test}</button>
      </form>
      {#if said}<p class={['said', { good: said.good }]} role="status">{said.text}</p>{/if}
    </div>

    <h2>{t.general}</h2>
    <div class="card row">
      {@render row('\uF2B7', t.language, '')}
      <select aria-label={t.language} value={kept.language ?? ''} onchange={(event) => void choose(event.currentTarget.value || null)}>
        <option value="">{t.likeWindows}</option>
        {#each boot.languages as { code, name } (code)}<option value={code}>{name}</option>{/each}
      </select>
    </div>
    {#if places?.created}
      <div class="card row">
        {@render row('\uE909', t.mapData, t.mapDataWhy(month(places.created), places.size))}
        <button class="button" onclick={removePlaces}>{t.delete}</button>
      </div>
    {/if}
    {#if kept.terminal !== null}
      <div class="card row">
        {@render row('\uE756', t.terminal, t.terminalWhy)}
        <Toggle label={t.terminal} checked={kept.terminal} onchange={async (wanted) => (kept.terminal = await terminal(wanted))} />
      </div>
    {/if}
    <div class="card row">
      {@render row('\uE895', t.updates, t.updatesWhy)}
      <Toggle label={t.updates} checked={kept.care.updates} onchange={(updates) => void change({ updates })} />
    </div>
    <div class="card row">
      {@render row('\uE946', t.about, found || t.version(boot.version))}
      <button class="link" onclick={() => visit('project')}>GitHub</button>
      <button class="link" onclick={() => visit('licenses')}>{t.licenses}</button>
      <button class="button" disabled={updates.looking} onclick={look}>{t.updateLook}</button>
    </div>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex: 1;
    justify-content: center;
    overflow: auto;
    padding: 12px var(--page-padding) var(--page-padding);
  }

  .column {
    width: 100%;
    max-width: 720px;
  }

  h1 {
    font: 600 28px/36px var(--font-display);
  }

  h2 {
    margin: 24px 0 8px;
    font-size: var(--font-size);
    font-weight: 600;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 18px;
    min-height: 68px;
    margin-bottom: 3px;
    padding: 13px 16px 13px 18px;
  }

  .icon {
    font-size: 20px;
  }

  .words {
    flex: 1;
    min-width: 200px;
  }

  .words b {
    font-weight: 400;
  }

  .hint {
    display: flex;
    flex-basis: 100%;
    align-items: center;
    gap: 12px;
    padding-left: 38px;
  }

  .hint p {
    flex: 1;
  }

  .hint .icon {
    color: var(--warn);
    font-size: 16px;
  }

  form {
    display: flex;
    flex-basis: 100%;
    gap: var(--space);
    padding-left: 38px;
  }

  .input {
    flex: 1;
  }

  .said {
    flex-basis: 100%;
    padding-left: 38px;
    color: var(--bad);
  }

  .said.good {
    color: var(--good);
  }

  select {
    height: 32px;
    min-width: 150px;
    padding: 0 8px;
    border: 1px solid var(--control-border);
    border-bottom-color: var(--control-border-bottom);
    border-radius: var(--radius-control);
    background: var(--control);
    color: var(--text);
    font: inherit;
  }

  select:disabled {
    opacity: 0.5;
  }

  option,
  optgroup {
    background: var(--flyout);
    color: var(--text);
  }
</style>
