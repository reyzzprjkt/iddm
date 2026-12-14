// Kontrak API dengan backend Rust/Tauri — jangan diubah sepihak.
export type Category = 'Compressed' | 'Video' | 'Music' | 'Documents' | 'Programs' | 'Others';
export type Status = 'queued' | 'downloading' | 'paused' | 'done' | 'error';

export interface Segment {
  start: number;
  end: number;
  downloaded: number;
}

export interface Download {
  id: string;
  url: string;
  filename: string;
  category: Category;
  dir: string;
  status: Status;
  total: number | null;
  downloaded: number;
  speedBps: number;
  connections: number;
  segments: Segment[];
  error: string | null;
  createdAt: number;
  finishedAt: number | null;
}

export interface Settings {
  downloadRoot: string;
  defaultConnections: number;
  maxConcurrent: number;
  speedLimitBps: number;
  themeMode: 'light' | 'dark' | 'system';
  accent: string;
  language: 'id' | 'en';
  clipboardWatch: boolean;
  notifications: boolean;
}

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const CATEGORIES: Category[] = ['Video', 'Music', 'Documents', 'Compressed', 'Programs', 'Others'];

const EXT_CATEGORY: Record<string, Category> = {};
const reg = (cat: Category, exts: string) => exts.split(' ').forEach((e) => (EXT_CATEGORY[e] = cat));
reg('Video', 'mp4 mkv avi mov webm wmv flv m4v mpg mpeg ts');
reg('Music', 'mp3 flac wav ogg m4a aac opus wma');
reg('Documents', 'pdf doc docx xls xlsx ppt pptx txt rtf epub odt ods odp csv md');
reg('Compressed', 'zip rar 7z tar gz bz2 xz zst cab iso img');
reg('Programs', 'exe msi dmg pkg apk deb rpm appimage bin run');

export function filenameFromUrl(url: string): string {
  try {
    const path = new URL(url).pathname;
    const last = decodeURIComponent(path.split('/').filter(Boolean).pop() ?? '');
    return last || 'unduhan';
  } catch {
    return 'unduhan';
  }
}

export function categoryFromName(name: string): Category {
  const ext = name.toLowerCase().split('.').pop() ?? '';
  return EXT_CATEGORY[ext] ?? 'Others';
}

export function hostFromUrl(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

// ---------- Format ----------
export function fmtBytes(n: number, lang: 'id' | 'en'): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let v = n;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  const num = v.toLocaleString(lang === 'id' ? 'id-ID' : 'en-US', {
    maximumFractionDigits: v >= 100 || i === 0 ? 0 : v >= 10 ? 1 : 2,
  });
  return `${num} ${units[i]}`;
}

export function fmtSpeed(bps: number, lang: 'id' | 'en'): { value: string; unit: string } {
  const s = fmtBytes(bps, lang);
  const [value, unit] = s.split(' ');
  return { value, unit: `${unit}/s` };
}

export function fmtEta(seconds: number, lang: 'id' | 'en'): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  const [hu, mu, su] = lang === 'id' ? ['jam', 'mnt', 'dtk'] : ['h', 'm', 's'];
  if (h > 0) return `${h} ${hu} ${m} ${mu}`;
  if (m > 0) return `${m} ${mu} ${s} ${su}`;
  return `${s} ${su}`;
}

export const pctOf = (d: Download): number =>
  d.total && d.total > 0 ? Math.min(100, Math.round((d.downloaded / d.total) * 100)) : d.status === 'done' ? 100 : 0;

// ---------- Data demo (hanya di luar Tauri, untuk preview/screenshot) ----------
const MB = 1024 * 1024;
const GB = 1024 * MB;

function makeSegments(total: number, fills: number[]): Segment[] {
  const n = fills.length;
  const size = Math.floor(total / n);
  return fills.map((f, i) => {
    const start = i * size;
    const end = i === n - 1 ? total : start + size;
    return { start, end, downloaded: Math.round(((end - start) * f) / 100) };
  });
}

function demoItem(p: Partial<Download> & Pick<Download, 'id' | 'url' | 'filename' | 'category' | 'status'>): Download {
  const segments = p.segments ?? [];
  return {
    dir: `Unduhan/IDDM/${p.category}`,
    total: null,
    downloaded: segments.reduce((a, s) => a + s.downloaded, 0),
    speedBps: 0,
    connections: segments.length || 8,
    segments,
    error: null,
    createdAt: Date.now(),
    finishedAt: null,
    ...p,
  };
}

export function demoDownloads(): Download[] {
  const now = Date.now();
  const items: Download[] = [
    demoItem({
      id: 'demo-1',
      url: 'https://releases.ubuntu.com/24.04/ubuntu-24.04.3-desktop-amd64.iso',
      filename: 'ubuntu-24.04.3-desktop-amd64.iso',
      category: 'Compressed',
      status: 'downloading',
      total: Math.round(5.8 * GB),
      speedBps: 24.6 * MB,
      createdAt: now - 4 * 60_000,
      segments: makeSegments(Math.round(5.8 * GB), [100, 100, 100, 100, 100, 100, 100, 100, 100, 92, 74, 58, 41, 26, 12, 4]),
    }),
    demoItem({
      id: 'demo-2',
      url: 'https://cdn.kelasdesain.id/tutorial-blender-untuk-pemula.mp4',
      filename: 'tutorial-blender-untuk-pemula.mp4',
      category: 'Video',
      status: 'downloading',
      total: Math.round(1.24 * GB),
      speedBps: 11.2 * MB,
      createdAt: now - 9 * 60_000,
      segments: makeSegments(Math.round(1.24 * GB), [100, 100, 100, 88, 63, 39, 17, 5]),
    }),
    demoItem({
      id: 'demo-3',
      url: 'https://drive.koleksi.id/dataset-foto-produk-umkm.zip',
      filename: 'dataset-foto-produk-umkm.zip',
      category: 'Compressed',
      status: 'paused',
      total: 842 * MB,
      createdAt: now - 32 * 60_000,
      segments: makeSegments(842 * MB, [100, 100, 100, 100, 100, 100, 96, 52]),
    }),
    demoItem({
      id: 'demo-4',
      url: 'https://download.blender.org/release/blender-4.2.1-windows-x64.msi',
      filename: 'blender-4.2.1-windows-x64.msi',
      category: 'Programs',
      status: 'queued',
      total: 312 * MB,
      connections: 16,
      createdAt: now - 2 * 60_000,
      segments: makeSegments(312 * MB, Array(16).fill(0)),
    }),
    demoItem({
      id: 'demo-5',
      url: 'https://cdn.podcast.id/podcast-ngobrol-teknologi-ep12.mp3',
      filename: 'podcast-ngobrol-teknologi-ep12.mp3',
      category: 'Music',
      status: 'done',
      total: Math.round(48.6 * MB),
      createdAt: now - 70 * 60_000,
      finishedAt: now - 55 * 60_000,
      segments: makeSegments(Math.round(48.6 * MB), [100, 100, 100, 100]),
    }),
    demoItem({
      id: 'demo-6',
      url: 'https://umkm.go.id/panduan-umkm-go-digital.pdf',
      filename: 'panduan-umkm-go-digital.pdf',
      category: 'Documents',
      status: 'done',
      total: Math.round(12.3 * MB),
      createdAt: now - 95 * 60_000,
      finishedAt: now - 80 * 60_000,
      segments: makeSegments(Math.round(12.3 * MB), [100, 100, 100, 100]),
    }),
    demoItem({
      id: 'demo-7',
      url: 'https://arsip.reyzzprjkt.my.id/arsip-proyek-portfolio-2026.tar.gz',
      filename: 'arsip-proyek-portfolio-2026.tar.gz',
      category: 'Compressed',
      status: 'done',
      total: Math.round(1.46 * GB),
      createdAt: now - 180 * 60_000,
      finishedAt: now - 150 * 60_000,
      segments: makeSegments(Math.round(1.46 * GB), Array(16).fill(100)),
    }),
  ];
  return items;
}

/** Kecepatan dasar simulasi demo per id (byte/dtk). */
export const demoBaseSpeed = (id: string): number =>
  id === 'demo-1' ? 24.6 * MB : id === 'demo-2' ? 11.2 * MB : (6 + Math.random() * 12) * MB;

/** Perkiraan ukuran file demo baru berdasarkan kategori. */
export function demoEstimateSize(cat: Category): number {
  const range: Record<Category, [number, number]> = {
    Video: [300 * MB, 2 * GB],
    Music: [4 * MB, 60 * MB],
    Documents: [1 * MB, 40 * MB],
    Compressed: [50 * MB, 900 * MB],
    Programs: [30 * MB, 1.2 * GB],
    Others: [5 * MB, 300 * MB],
  };
  const [lo, hi] = range[cat];
  return Math.round(lo + Math.random() * (hi - lo));
}

export function splitSegments(total: number, connections: number): Segment[] {
  return makeSegments(total, Array(connections).fill(0));
}

export const defaultSettings: Settings = {
  downloadRoot: 'Unduhan',
  defaultConnections: 16,
  maxConcurrent: 2,
  speedLimitBps: 0,
  themeMode: 'system',
  accent: '#0b82ff',
  language: 'id',
  clipboardWatch: true,
  notifications: true,
};

export const ACCENT_PRESETS: { key: 'red' | 'blue' | 'green' | 'purple' | 'orange' | 'pink'; hex: string }[] = [
  { key: 'red', hex: '#c8102e' },
  { key: 'blue', hex: '#0b82ff' },
  { key: 'green', hex: '#0e7c6b' },
  { key: 'purple', hex: '#7c3aed' },
  { key: 'orange', hex: '#ea580c' },
  { key: 'pink', hex: '#db2777' },
];

/** Teks di atas warna aksen: putih atau hitam, dari luminansi relatif. */
export function inkOn(hex: string): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return '#ffffff';
  const n = parseInt(m[1], 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.35 ? '#1a1210' : '#ffffff';
}
