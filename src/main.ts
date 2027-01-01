import { listen } from '@tauri-apps/api/event';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { boot, ready, type Accent, type Outfit } from './lib/core';
import { look } from './lib/look.svelte';
import { setTexts } from './lib/text.svelte';

const root = document.documentElement;
setTexts(boot.texts);
root.toggleAttribute('data-mica', boot.mica);
root.dataset.system = boot.system;

function applyAccent(accent: Accent | null) {
  if (!accent) return;
  root.style.setProperty('--system-accent-dark', accent.dark);
  root.style.setProperty('--system-accent-light', accent.light);
}
applyAccent(boot.accent);
void listen<Accent | null>('accent', (event) => (applyAccent(event.payload), look.changed()));

// Everything the program brings along lies in a layer of its own (see vite.config.ts), so the theme always wins.
const theme = document.head.appendChild(document.createElement('style'));
const applyLook = ({ css }: Outfit) => (theme.textContent = css);
applyLook(boot.look);
void listen<Outfit>('look', (event) => (applyLook(event.payload), look.changed()));

// Browser habits that have no place in a program: its menu, reloading, printing, searching, dropping files.
addEventListener('contextmenu', (event) => {
  if (!(event.target instanceof HTMLInputElement) && !getSelection()?.toString()) event.preventDefault();
});
addEventListener('keydown', (event) => {
  if (['F3', 'F5', 'F7'].includes(event.key) || (event.ctrlKey && 'fgjpru'.includes(event.key.toLowerCase()))) event.preventDefault();
});
for (const type of ['dragover', 'drop'] as const) addEventListener(type, (event) => event.preventDefault());

mount(App, { target: document.getElementById('app')! });

// Two frames later the first picture is on the glass. A window that is not open yet draws nothing: it has to open first.
if (document.hidden) void ready();
else requestAnimationFrame(() => requestAnimationFrame(() => void ready()));
