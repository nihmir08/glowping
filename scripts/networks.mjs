// Packs the table "which address belongs to which network" into crates/data/assets/networks.bin.
// Source: https://iptoasn.com (public domain). Before a release, download ip2asn-combined.tsv.gz there and run:
//   node scripts/networks.mjs <path to ip2asn-combined.tsv.gz>
//
// Format, all numbers little endian:
//   "GPN1", then six u32: blocks v4, blocks v6, bytes v4, bytes v6, networks, bytes of names
//   block index v4: first address (u32) and offset into the entries (u32) per block
//   block index v6: first address (upper 64 bits as u64) and offset (u32) per block
//   entries: per entry the distance to the previous start and the number of the network, both as varint (7 bits per
//            byte, high bit = more follows); the first distance of a block is 0
//   networks: AS number (u32), offset of the name (u32); then the names as UTF-8: two letters country, then the text
// A range reaches up to the next start. Network 0 stands for "belongs to nobody".
import { readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';

const BLOCK = 64;

/** Names people know, where the official one is a different company name or a riddle. */
const KNOWN = {
  // Access providers in Germany, Austria and Switzerland
  680: 'DFN', 3209: 'Vodafone', 3303: 'Swisscom', 3320: 'Telekom', 6730: 'Sunrise', 6805: 'O2', 8412: 'Magenta', 8422: 'NetCologne', 8447: 'A1', 8767: 'M-net', 8881: '1&1',
  9145: 'EWE TEL', 13030: 'Init7', 13045: 'htp', 15943: 'wilhelm.tel', 20676: 'Plusnet', 20880: 'PŸUR', 42652: 'Deutsche Glasfaser', 60294: 'Deutsche Glasfaser',
  // Networks in between
  174: 'Cogent', 1273: 'Vodafone', 1299: 'Arelion', 2914: 'NTT', 3257: 'GTT', 3356: 'Lumen', 3491: 'PCCW', 5511: 'Orange', 6453: 'Tata', 6461: 'Zayo', 6762: 'Sparkle', 6830: 'Liberty Global', 6939: 'Hurricane Electric',
  8220: 'Colt', 9002: 'RETN', 12956: 'Telxius',
  // Targets
  714: 'Apple', 2906: 'Netflix', 6185: 'Apple', 6507: 'Riot Games', 8068: 'Microsoft', 8075: 'Microsoft', 8560: 'IONOS', 13335: 'Cloudflare', 13414: 'X', 14061: 'DigitalOcean', 14618: 'Amazon', 15169: 'Google', 16276: 'OVHcloud',
  16509: 'Amazon', 19281: 'Quad9', 19679: 'Dropbox', 20473: 'Vultr', 20940: 'Akamai', 22616: 'Zscaler', 24940: 'Hetzner', 30823: 'aurologic', 32590: 'Valve', 32934: 'Meta', 36459: 'GitHub', 36692: 'Cisco OpenDNS', 45102: 'Alibaba',
  49544: 'i3D.net', 51167: 'Contabo', 54113: 'Fastly', 57976: 'Blizzard', 58212: 'dataforest', 60068: 'CDN77', 63949: 'Akamai', 197540: 'netcup', 396982: 'Google Cloud',
};

const LEGAL =
  /(?:,|\s|&|\band\b)+(?:inc|incorporated|llc|l\.l\.c|ltd|limited|ltda|gmbh|mbh|ag|se|kg|kgaa|ug|ohg|e\.?k|e\.?v|b\.?v|n\.?v|s\.?a|s\.?a\.?s|s\.?l|s\.?p\.?a|s\.?r\.?l|s\.?r\.?o|a\.?s|a\/s|asa|aps|ab|oy|oyj|corp|corporation|co|company|plc|pbc|l\.?p|sp\. ?z ?o\.? ?o|pty|pvt|private|kft|zrt|d\.?o\.?o|ooo|jsc|cjsc|pjsc|ojsc|haftungsbeschr(?:ä|ae)nkt|\(haftungsbeschr(?:ä|ae)nkt\))\.?,?$/i;

/** "HETZNER-AS Hetzner Online GmbH" or "GITHUB - GitHub, Inc." without short name and legal form. */
function readable(text) {
  const split = text.indexOf(' - ');
  let name = split > 0 && !text.slice(0, split).includes(' ') ? text.slice(split + 3) : text.includes(' ') ? text.slice(text.indexOf(' ') + 1) : text.replace(/[-_](?:AS|ASN|NET|AS-AP|MNT)$/i, '');
  name = name.replace(/^.* trading as /i, '').replace(/["“”]/g, '').replace(/^(?:JSC|PJSC|OJSC|CJSC|LLC|OOO|PT|PT\.|CV\.)\s+/i, '').trim();
  for (let before = ''; before !== name; ) (before = name), (name = name.replace(LEGAL, '').trim());
  return name || text;
}
const source = process.argv[2];
if (!source) throw new Error('Usage: node scripts/networks.mjs <ip2asn-combined.tsv.gz>');

const v4 = (text) => text.split('.').reduce((sum, part) => sum * 256 + Number(part), 0);
/** The upper 64 bits; networks are never smaller than that. */
function v6(text) {
  const [head, tail] = text.split('::');
  const left = head ? head.split(':') : [];
  const right = tail ? tail.split(':') : [];
  const parts = tail === undefined ? left : [...left, ...Array(8 - left.length - right.length).fill('0'), ...right];
  return parts.slice(0, 4).reduce((sum, part) => (sum << 16n) | BigInt(parseInt(part, 16)), 0n);
}

const networks = new Map([['0', { id: 0, asn: 0, text: '' }]]);
const ranges = { v4: [], v6: [] };
const end = {};
function add(list, start, id) {
  const last = list.at(-1);
  if (last && last.start === start) last.id = id;
  else if (!last || last.id !== id) list.push({ start, id });
}
for (const line of gunzipSync(readFileSync(source)).toString('utf8').split('\n')) {
  if (!line) continue;
  const [from, to, asn, country, text] = line.split('\t');
  const six = from.includes(':');
  if (!networks.has(asn)) networks.set(asn, { id: networks.size, asn: Number(asn), text: (country.length === 2 ? country : '  ') + (KNOWN[asn] ?? readable(text)) });
  const [kind, value, one] = six ? ['v6', v6, 1n] : ['v4', v4, 1];
  // What lies between two lines belongs to nobody.
  if (end[kind] !== undefined && value(from) > end[kind] + one) add(ranges[kind], end[kind] + one, 0);
  add(ranges[kind], value(from), networks.get(asn).id);
  end[kind] = value(to);
}

if (process.argv.includes('--show')) {
  const raw = new Map(gunzipSync(readFileSync(source)).toString('utf8').split('\n').map((line) => line.split('\t')).map(([, , asn, , text]) => [asn, text]));
  for (const asn of Object.keys(KNOWN)) console.log(asn.padStart(7), KNOWN[asn].padEnd(20), raw.get(asn) ?? 'NOT IN THE DATA, remove it');
  let n = 0;
  for (const [asn, { text }] of networks) if (++n % 1500 === 3) console.log(asn.padStart(7), text.padEnd(44), raw.get(asn));
}

add(ranges.v4, end.v4 + 1, 0);
add(ranges.v6, end.v6 + 1n, 0);

const varint = (out, value) => {
  let v = BigInt(value);
  while (v > 127n) (out.push(Number(v & 127n) | 128), (v >>= 7n));
  out.push(Number(v));
};
function pack(list) {
  const entries = [];
  const blocks = [];
  let previous;
  list.forEach(({ start, id }, i) => {
    if (i % BLOCK === 0) (blocks.push({ start, offset: entries.length }), (previous = start));
    varint(entries, BigInt(start) - BigInt(previous));
    varint(entries, id);
    previous = start;
  });
  return { blocks, entries: Buffer.from(entries) };
}
const [four, six] = [pack(ranges.v4), pack(ranges.v6)];

const names = [];
let nameBytes = 0;
const table = Buffer.alloc(networks.size * 8);
[...networks.values()].forEach(({ asn, text }, i) => {
  table.writeUInt32LE(asn, i * 8);
  table.writeUInt32LE(nameBytes, i * 8 + 4);
  const name = Buffer.from(text);
  names.push(name);
  nameBytes += name.length;
});

const head = Buffer.alloc(28);
head.write('GPN1');
[four.blocks.length, six.blocks.length, four.entries.length, six.entries.length, networks.size, nameBytes].forEach((n, i) => head.writeUInt32LE(n, 4 + i * 4));
const index4 = Buffer.alloc(four.blocks.length * 8);
four.blocks.forEach(({ start, offset }, i) => (index4.writeUInt32LE(start, i * 8), index4.writeUInt32LE(offset, i * 8 + 4)));
const index6 = Buffer.alloc(six.blocks.length * 12);
six.blocks.forEach(({ start, offset }, i) => (index6.writeBigUInt64LE(start, i * 12), index6.writeUInt32LE(offset, i * 12 + 8)));

const file = Buffer.concat([head, index4, index6, four.entries, six.entries, table, ...names]);
writeFileSync(new URL('../crates/data/assets/networks.bin', import.meta.url), file);
console.log(`${ranges.v4.length} ranges v4, ${ranges.v6.length} ranges v6, ${networks.size} networks, ${(file.length / 1e6).toFixed(1)} MB (names ${(nameBytes / 1e6).toFixed(1)} MB)`);
