import { boot, copyPicture as handOver, report, save } from './core';
import type { Shown } from './measurement.svelte';
import { notice } from './message.svelte';
import { picture } from './picture';
import { t } from './text.svelte';

async function attempt(what: () => Promise<string | void>) {
  try {
    const said = await what();
    if (said) notice.show(said);
  } catch (error) {
    console.warn(error);
    notice.show(t.failedNotice);
  }
}

export const copyText = (shown: Shown) =>
  attempt(async () => {
    const text = shown.source && (await report(shown.source, 'text'));
    if (!text) return;
    await navigator.clipboard.writeText(text);
    return t.copiedNotice;
  });

export const copyPicture = (shown: Shown) =>
  attempt(async () => {
    const canvas = picture(shown);
    if (!canvas) return;
    const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done));
    if (boot.system === 'linux') {
      if (!(await handOver(await blob!.arrayBuffer()))) throw new Error('The picture was not accepted');
    } else await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob! })]);
    return t.copiedNotice;
  });

export const saveFile = (shown: Shown) =>
  attempt(async () => {
    if (shown.source && (await save(shown.source))) return t.savedNotice;
  });

export const shareItems = (shown: Shown) => [
  { icon: '\uE8C8', text: t.copyText, keys: `${t.ctrl}+C`, act: () => void copyText(shown) },
  { icon: '\uE722', text: t.copyPicture, act: () => void copyPicture(shown) },
  null,
  { icon: '\uE74E', text: t.saveAs, keys: `${t.ctrl}+S`, act: () => void saveFile(shown) },
];
