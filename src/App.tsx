import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { dicts, type Dict } from './i18n';
import {
  ACCENT_PRESETS, CATEGORIES, categoryFromName, defaultSettings, demoBaseSpeed,
  demoDownloads, demoEstimateSize, filenameFromUrl, fmtBytes, fmtEta, fmtSpeed,
  hostFromUrl, inkOn, isTauri, pctOf, splitSegments,
  type Category, type Download, type Settings,
} from './lib';

/* Ikon SVG inline (gaya mockup yang disetujui) */
const I = {
  logo: (
    <svg className="logo" viewBox="0 0 48 48" aria-hidden="true">
      <rect width="48" height="48" rx="10.5" style={{ fill: 'var(--primary)' }} />
      <polygon points="12,10.9 24,18.4 36,10.9 36,15 24,22.5 12,15" fill="#fff" opacity="0.45" />
      <polygon points="12,18 24,25.5 36,18 36,22.1 24,29.6 12,22.1" fill="#fff" opacity="0.7" />
      <polygon points="12,25.1 24,32.6 36,25.1 36,29.3 24,36.8 12,29.3" fill="#fff" />
    </svg>
  ),
  list: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><path d="M4 6h16M4 12h16M4 18h10" /></svg>,
  download: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M12 3v12m0 0 5-5m-5 5-5-5M4 21h16" /></svg>,
  check: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M20 6 9 17l-5-5" /></svg>,
  video: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><rect x="3" y="5" width="18" height="14" rx="3" /><path d="m10 9 5 3-5 3z" fill="currentColor" stroke="none" /></svg>,
  music: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M9 18V5l12-2v13" /><circle cx="6" cy="18" r="3" /><circle cx="18" cy="16" r="3" /></svg>,
  doc: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><path d="M6 2h9l5 5v15H6z" /><path d="M14 2v6h6" /></svg>,
  archive: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><rect x="3" y="4" width="18" height="5" rx="1" /><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9M10 13h4" /></svg>,
  grid: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><rect x="3" y="3" width="8" height="8" rx="2" /><rect x="13" y="3" width="8" height="8" rx="2" /><rect x="3" y="13" width="8" height="8" rx="2" /><rect x="13" y="13" width="8" height="8" rx="2" /></svg>,
  clock: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 3" /></svg>,
  gear: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><circle cx="12" cy="12" r="3" /><path d="M19 12a7 7 0 0 0-.1-1.2l2-1.6-2-3.4-2.4 1a7 7 0 0 0-2-1.2L14 3h-4l-.5 2.6a7 7 0 0 0-2 1.2l-2.4-1-2 3.4 2 1.6A7 7 0 0 0 5 12c0 .4 0 .8.1 1.2l-2 1.6 2 3.4 2.4-1a7 7 0 0 0 2 1.2L10 21h4l.5-2.6a7 7 0 0 0 2-1.2l2.4 1 2-3.4-2-1.6c.1-.4.1-.8.1-1.2Z" /></svg>,
  plus: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round"><path d="M12 5v14M5 12h14" /></svg>,
  pause: <svg viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4" height="16" rx="1" /><rect x="14" y="4" width="4" height="16" rx="1" /></svg>,
  play: <svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 4.5v15l13-7.5z" /></svg>,
  folder: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>,
  x: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round"><path d="M6 6l12 12M18 6 6 18" /></svg>,
  search: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><circle cx="11" cy="11" r="7" /><path d="m21 21-4.3-4.3" /></svg>,
  moon: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" /></svg>,
  sun: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><circle cx="12" cy="12" r="4" /><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></svg>,
  gauge: <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><path d="M4 14a8 8 0 1 1 16 0" /><path d="M12 14l4-4" /><path d="M2 18h20" /></svg>,
  bolt: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><path d="M13 2 4 14h6l-1 8 9-12h-6z" /></svg>,
  copy: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round"><rect x="9" y="9" width="12" height="12" rx="2" /><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" /></svg>,
  db: <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinejoin="round"><ellipse cx="12" cy="5" rx="8" ry="3" /><path d="M4 5v14c0 1.7 3.6 3 8 3s8-1.3 8-3V5" /><path d="M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3" /></svg>,
};

const CAT_ICON: Record<Category, React.ReactNode> = {
  Video: I.video, Music: I.music, Documents: I.doc,
  Compressed: I.archive, Programs: I.grid, Others: I.folder,
};
const catLabel = (t: Dict, c: Category) =>
  ({ Video: t.catVideo, Music: t.catMusic, Documents: t.catDocuments, Compressed: t.catCompressed, Programs: t.catPrograms, Others: t.catOthers })[c];

type View = 'all' | 'downloading' | 'done' | 'queue' | 'schedule' | 'settings' | Category;
const MB = 1024 * 1024;

/* Query param khusus screenshot bukti — hanya berpengaruh di mode demo. */
const query = !isTauri ? new URLSearchParams(location.search) : new URLSearchParams();
const queryOverride: Partial<Settings> = {};
if (query.get('theme') === 'dark' || query.get('theme') === 'light') queryOverride.themeMode = query.get('theme') as Settings['themeMode'];
if (/^#[0-9a-f]{6}$/i.test(query.get('accent') ?? '')) queryOverride.accent = query.get('accent')!;
if (query.get('lang') === 'en' || query.get('lang') === 'id') queryOverride.language = query.get('lang') as Settings['language'];

function loadDemoSettings(): Settings {
  try {
    const raw = localStorage.getItem('iddm-settings');
    if (raw) return { ...defaultSettings, ...JSON.parse(raw) };
  } catch { /* abaikan */ }
  return defaultSettings;
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: inv } = await import('@tauri-apps/api/core');
  return inv<T>(cmd, args);
}

export default function App() {
  const [downloads, setDownloads] = useState<Download[]>(() => (isTauri ? [] : demoDownloads()));
  const [settings, setSettings] = useState<Settings>(() => (isTauri ? defaultSettings : loadDemoSettings()));
  const [override, setOverride] = useState<Partial<Settings>>(queryOverride);
  const eff: Settings = { ...settings, ...override };
  const t = dicts[eff.language];
  const lang = eff.language;

  const [view, setView] = useState<View>(query.get('view') === 'settings' ? 'settings' : 'all');
  const [search, setSearch] = useState('');
  const [mobileSearch, setMobileSearch] = useState(false);
  const [dialog, setDialog] = useState<string | null>(query.get('dialog') === '1' ? 'https://releases.ubuntu.com/24.04/ubuntu-24.04.3-desktop-amd64.iso' : null);
  const [deleteId, setDeleteId] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [clipUrl, setClipUrl] = useState<string | null>(null);
  const [systemDark, setSystemDark] = useState(() => matchMedia('(prefers-color-scheme: dark)').matches);
  const [history, setHistory] = useState<number[]>(() =>
    isTauri ? [0] : [9, 13, 11, 17, 21, 19, 26, 23, 30, 28, 33, 31, 35.8].map((v) => v * MB),
  );

  const settingsRef = useRef(eff);
  settingsRef.current = eff;
  const downloadsRef = useRef(downloads);
  downloadsRef.current = downloads;
  const holdRef = useRef(new Set<string>()); // demo: antrian manual, jangan auto-start
  const baseRef = useRef(new Map<string, number>());
  const lastClipRef = useRef('');

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 4000);
  }, []);
  const fail = useCallback((e: unknown) => showToast(dicts[settingsRef.current.language].errorGeneric(String(e))), [showToast]);

  /* ---------- Tema & aksen: berubah langsung ---------- */
  const resolvedTheme = eff.themeMode === 'system' ? (systemDark ? 'dark' : 'light') : eff.themeMode;
  useEffect(() => {
    const mq = matchMedia('(prefers-color-scheme: dark)');
    const on = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  useEffect(() => {
    const el = document.documentElement;
    el.dataset.theme = resolvedTheme;
    el.lang = lang;
    el.style.setProperty('--primary-raw', eff.accent);
    el.style.setProperty('--accent-ink', inkOn(eff.accent));
  }, [resolvedTheme, eff.accent, lang]);

  const baseSettingsRef = useRef(settings);
  baseSettingsRef.current = settings;
  const updateSettings = useCallback((patch: Partial<Settings>) => {
    setOverride((o) => {
      const next = { ...o };
      (Object.keys(patch) as (keyof Settings)[]).forEach((k) => delete next[k]);
      return next;
    });
    const next = { ...baseSettingsRef.current, ...patch };
    baseSettingsRef.current = next;
    setSettings(next);
    if (isTauri) invoke('update_settings', { settings: next }).catch(fail);
    else { try { localStorage.setItem('iddm-settings', JSON.stringify(next)); } catch { /* abaikan */ } }
  }, [fail]);

  /* ---------- Tauri: muat data + event hidup ---------- */
  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        const [list, s] = await Promise.all([
          invoke<Download[]>('list_downloads'),
          invoke<Settings>('get_settings'),
        ]);
        setDownloads(list);
        setSettings({ ...defaultSettings, ...s });
        const { listen } = await import('@tauri-apps/api/event');
        unlisten = await listen<Download[]>('iddm://downloads', (e) => setDownloads(e.payload));
      } catch (e) { fail(e); }
    })();
    return () => unlisten?.();
  }, [fail]);

  /* ---------- Demo: simulasi segmen & kecepatan ---------- */
  useEffect(() => {
    if (isTauri) return;
    const tick = () => {
      const s = settingsRef.current;
      setDownloads((prev) => {
        const active = prev.filter((d) => d.status === 'downloading');
        const speeds = new Map(active.map((d) => {
          if (!baseRef.current.has(d.id)) baseRef.current.set(d.id, demoBaseSpeed(d.id));
          return [d.id, baseRef.current.get(d.id)! * (0.85 + Math.random() * 0.3)];
        }));
        const sum = [...speeds.values()].reduce((a, b) => a + b, 0);
        const scale = s.speedLimitBps > 0 && sum > s.speedLimitBps ? s.speedLimitBps / sum : 1;
        let next = prev.map((d) => {
          if (d.status !== 'downloading' || !d.total) return d;
          const speed = speeds.get(d.id)! * scale;
          let bytes = speed * 0.7;
          const open = d.segments.filter((sg) => sg.downloaded < sg.end - sg.start);
          const weights = open.map(() => 0.2 + Math.random());
          const wSum = weights.reduce((a, b) => a + b, 0) || 1;
          const segments = d.segments.map((sg) => {
            const i = open.indexOf(sg);
            if (i < 0) return sg;
            const add = Math.min(sg.end - sg.start - sg.downloaded, (bytes * weights[i]) / wSum);
            return { ...sg, downloaded: sg.downloaded + add };
          });
          const downloaded = segments.reduce((a, sg) => a + sg.downloaded, 0);
          if (downloaded >= d.total) {
            return { ...d, segments, downloaded: d.total, status: 'done' as const, speedBps: 0, finishedAt: Date.now() };
          }
          return { ...d, segments, downloaded, speedBps: speed };
        });
        // Promosikan antrian (kecuali yang dimasukkan manual) saat ada slot.
        let slots = s.maxConcurrent - next.filter((d) => d.status === 'downloading').length;
        if (slots > 0) {
          next = next.map((d) => {
            if (slots > 0 && d.status === 'queued' && !holdRef.current.has(d.id)) {
              slots--;
              return { ...d, status: 'downloading' as const };
            }
            return d;
          });
        }
        return next;
      });
    };
    const id = setInterval(tick, 700);
    return () => clearInterval(id);
  }, []);

  /* ---------- Riwayat kecepatan untuk sparkline ---------- */
  const totalSpeed = downloads.filter((d) => d.status === 'downloading').reduce((a, d) => a + d.speedBps, 0);
  const totalSpeedRef = useRef(0);
  totalSpeedRef.current = totalSpeed;
  useEffect(() => {
    const id = setInterval(() => setHistory((h) => [...h.slice(-39), totalSpeedRef.current]), 1000);
    return () => clearInterval(id);
  }, []);

  /* ---------- Pantau clipboard (Tauri desktop saja) ---------- */
  useEffect(() => {
    if (!isTauri || !eff.clipboardWatch) return;
    let stop = false;
    let timer: ReturnType<typeof setInterval> | undefined;
    (async () => {
      try {
        const { readText } = await import('@tauri-apps/plugin-clipboard-manager');
        timer = setInterval(async () => {
          if (stop) return;
          try {
            const text = (await readText())?.trim() ?? '';
            if (/^https?:\/\/\S+$/i.test(text) && text !== lastClipRef.current
              && !downloadsRef.current.some((d) => d.url === text)) {
              lastClipRef.current = text;
              setClipUrl(text);
            }
          } catch { /* clipboard kosong/bukan teks */ }
        }, 1500);
      } catch { /* plugin tidak tersedia */ }
    })();
    return () => { stop = true; if (timer) clearInterval(timer); };
  }, [eff.clipboardWatch]);

  /* ---------- Aksi ---------- */
  const refresh = useCallback(async () => {
    if (isTauri) setDownloads(await invoke<Download[]>('list_downloads'));
  }, []);

  const act = useCallback(async (cmd: string, args: Record<string, unknown>, demo: () => void) => {
    if (!isTauri) { demo(); return; }
    try { await invoke(cmd, args); await refresh(); } catch (e) { fail(e); }
  }, [refresh, fail]);

  const demoPatch = (id: string, patch: Partial<Download>) =>
    setDownloads((prev) => prev.map((d) => (d.id === id ? { ...d, ...patch } : d)));

  const pauseOne = (d: Download) =>
    act('pause_download', { id: d.id }, () => demoPatch(d.id, { status: 'paused', speedBps: 0 }));

  const resumeOne = (d: Download) =>
    act('resume_download', { id: d.id }, () => {
      holdRef.current.delete(d.id);
      const active = downloadsRef.current.filter((x) => x.status === 'downloading').length;
      demoPatch(d.id, { status: active < settingsRef.current.maxConcurrent ? 'downloading' : 'queued', error: null });
    });

  const removeOne = (id: string, deleteFile: boolean) => {
    setDeleteId(null);
    act('remove_download', { id, deleteFile }, () =>
      setDownloads((prev) => prev.filter((d) => d.id !== id)));
  };

  const pauseAll = () =>
    act('pause_all', {}, () =>
      setDownloads((prev) => prev.map((d) => (d.status === 'downloading' ? { ...d, status: 'paused' as const, speedBps: 0 } : d))));

  const resumeAll = () =>
    act('resume_all', {}, () => {
      holdRef.current.clear();
      let slots = settingsRef.current.maxConcurrent;
      setDownloads((prev) => prev.map((d) => {
        if (d.status === 'downloading') { slots--; return d; }
        if ((d.status === 'paused' || d.status === 'queued' || d.status === 'error') && slots > 0) {
          slots--;
          return { ...d, status: 'downloading' as const, error: null };
        }
        if (d.status === 'paused' || d.status === 'error') return { ...d, status: 'queued' as const, error: null };
        return d;
      }));
    });

  const addDownload = async (url: string, filename: string | null, connections: number, startNow: boolean) => {
    if (isTauri) {
      try {
        await invoke('add_download', { url, filename, connections, startNow });
        await refresh();
      } catch (e) { fail(e); }
      return;
    }
    const name = filename || filenameFromUrl(url);
    const category = categoryFromName(name);
    const total = demoEstimateSize(category);
    const id = `demo-${Date.now()}`;
    const active = downloadsRef.current.filter((d) => d.status === 'downloading').length;
    const start = startNow && active < settingsRef.current.maxConcurrent;
    if (!startNow) holdRef.current.add(id);
    const item: Download = {
      id, url, filename: name, category,
      dir: `${settingsRef.current.downloadRoot}/IDDM/${category}`,
      status: start ? 'downloading' : 'queued',
      total, downloaded: 0, speedBps: 0, connections,
      segments: splitSegments(total, connections),
      error: null, createdAt: Date.now(), finishedAt: null,
    };
    setDownloads((prev) => [item, ...prev]);
    setView('all');
  };

  const openFolder = (d: Download) => {
    if (!isTauri) { showToast(t.demoFolderToast(`IDDM/${d.category}`)); return; }
    invoke('open_download_folder', { id: d.id }).catch(fail);
  };

  const pickFolder = async () => {
    if (!isTauri) return;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const picked = await open({ directory: true, multiple: false, defaultPath: eff.downloadRoot || undefined });
      if (typeof picked === 'string') updateSettings({ downloadRoot: picked });
    } catch (e) { fail(e); }
  };

  const toggleNotifications = async (on: boolean) => {
    updateSettings({ notifications: on });
    if (isTauri && on) {
      try {
        const n = await import('@tauri-apps/plugin-notification');
        if (!(await n.isPermissionGranted())) await n.requestPermission();
      } catch { /* abaikan */ }
    }
  };

  /* ---------- Turunan tampilan ---------- */
  const counts = useMemo(() => ({
    all: downloads.length,
    downloading: downloads.filter((d) => d.status === 'downloading').length,
    done: downloads.filter((d) => d.status === 'done').length,
    queued: downloads.filter((d) => d.status === 'queued').length,
    paused: downloads.filter((d) => d.status === 'paused').length,
    cat: Object.fromEntries(CATEGORIES.map((c) => [c, downloads.filter((d) => d.category === c).length])) as Record<Category, number>,
  }), [downloads]);

  const visible = useMemo(() => {
    let list = [...downloads].sort((a, b) => b.createdAt - a.createdAt);
    if (view === 'downloading') list = list.filter((d) => d.status === 'downloading');
    else if (view === 'done') list = list.filter((d) => d.status === 'done');
    else if (view === 'queue' || view === 'schedule') list = list.filter((d) => d.status === 'queued');
    else if (view !== 'all' && view !== 'settings') list = list.filter((d) => d.category === view);
    const q = search.trim().toLowerCase();
    if (q) list = list.filter((d) => d.filename.toLowerCase().includes(q) || d.url.toLowerCase().includes(q));
    return list;
  }, [downloads, view, search]);

  const activeConns = downloads.filter((d) => d.status === 'downloading').reduce((a, d) => a + d.connections, 0);
  const today = new Date().toDateString();
  const doneToday = downloads.filter((d) => d.status === 'done' && d.finishedAt && new Date(d.finishedAt).toDateString() === today);
  const doneTodaySize = doneToday.reduce((a, d) => a + (d.total ?? d.downloaded), 0);
  const peak = Math.max(...history, totalSpeed);
  const speedFmt = fmtSpeed(totalSpeed, lang);

  const title = view === 'all' ? t.allDownloads
    : view === 'downloading' ? t.downloading
    : view === 'done' ? t.done
    : view === 'queue' ? t.queueSchedule
    : view === 'schedule' ? t.schedule
    : view === 'settings' ? t.settings
    : catLabel(t, view);

  const limitOptions = [0, MB, 5 * MB, 10 * MB];
  const limitValue = limitOptions.includes(eff.speedLimitBps) ? String(eff.speedLimitBps) : 'custom';

  const spark = useMemo(() => {
    const max = Math.max(...history, 1);
    const pts = history.map((v, i) => `${(i / Math.max(history.length - 1, 1)) * 200},${42 - (v / max) * 36}`);
    return { line: `M${pts.join(' L')}`, area: `M${pts.join(' L')} L200 44 L0 44 Z` };
  }, [history]);

  const navBtn = (v: View, icon: React.ReactNode, label: string, count?: number) => (
    <button key={v} className={`nav-item${view === v ? ' active' : ''}`} onClick={() => setView(v)}>
      {icon}{label}{count !== undefined && <span className="count">{count}</span>}
    </button>
  );

  const cardProps = { t, lang, onPause: pauseOne, onResume: resumeOne, onFolder: openFolder, onDelete: setDeleteId };
  const isListView = view !== 'settings';
  const showStats = view === 'all' || view === 'downloading' || view === 'done' || CATEGORIES.includes(view as Category);

  return (
    <div className="app">
      {/* ===== Sidebar (desktop) ===== */}
      <aside className="sidebar">
        <div className="brand">{I.logo}<div><h1>IDDM</h1><p>{t.tagline}</p></div></div>
        {!isTauri && <span className="demo-badge">{t.demoBadge}</span>}
        <div className="nav-label">{t.navDownloads}</div>
        {navBtn('all', I.list, t.all, counts.all)}
        {navBtn('downloading', I.download, t.downloading, counts.downloading)}
        {navBtn('done', I.check, t.done, counts.done)}
        <div className="nav-label">{t.categories}</div>
        {CATEGORIES.map((c) => navBtn(c, CAT_ICON[c], catLabel(t, c), counts.cat[c]))}
        <div className="nav-label">{t.navOther}</div>
        {navBtn('queue', I.clock, t.queueSchedule, counts.queued)}
        {navBtn('settings', I.gear, t.settings)}
        <div className="side-foot">
          <div className="sf-title">{t.totalSpeed}</div>
          <div className="sf-speed">{speedFmt.value} <small>{speedFmt.unit}</small></div>
          <div className="sf-sub">{t.activeDownloads(counts.downloading, activeConns)}</div>
          <svg className="spark" viewBox="0 0 200 44" preserveAspectRatio="none" aria-hidden="true">
            <path d={spark.area} style={{ fill: 'var(--primary)' }} opacity="0.14" />
            <path d={spark.line} fill="none" style={{ stroke: 'var(--primary)' }} strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </div>
      </aside>

      <main className="main">
        {/* ===== Mobile top ===== */}
        <div className="mobile-top">
          {I.logo}
          <div><h1>IDDM</h1><p>{t.tagline}</p></div>
          <div className="spacer" />
          <button className="icon-btn" aria-label={t.search} onClick={() => setMobileSearch((v) => !v)}>{I.search}</button>
          <button className="icon-btn" aria-label={resolvedTheme === 'dark' ? t.lightMode : t.darkMode}
            onClick={() => updateSettings({ themeMode: resolvedTheme === 'dark' ? 'light' : 'dark' })}>
            {resolvedTheme === 'dark' ? I.sun : I.moon}
          </button>
        </div>
        {mobileSearch && (
          <div className="mobile-search">
            <div className="search">{I.search}
              <input autoFocus value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t.searchPlaceholder} />
            </div>
          </div>
        )}

        {/* ===== Toolbar (desktop) ===== */}
        <div className="toolbar">
          <h2>{title}</h2>
          <button className="btn primary" onClick={() => setDialog('')}>{I.plus}<span className="btn-label">{t.addUrl}</span></button>
          <button className="btn" onClick={pauseAll}>{I.pause}<span className="btn-label">{t.pauseAll}</span></button>
          <button className="btn" onClick={resumeAll}>{I.play}<span className="btn-label">{t.resumeAll}</span></button>
          <div className="spacer" />
          <label className="limit" title={t.speedLimit}>{I.gauge}
            <select aria-label={t.speedLimit} value={limitValue}
              onChange={(e) => updateSettings({ speedLimitBps: Number(e.target.value) })}>
              <option value="0">{t.noLimit}</option>
              <option value={MB}>1 MB/s</option>
              <option value={5 * MB}>5 MB/s</option>
              <option value={10 * MB}>10 MB/s</option>
              {limitValue === 'custom' && (
                <option value="custom">{fmtSpeed(eff.speedLimitBps, lang).value} {fmtSpeed(eff.speedLimitBps, lang).unit}</option>
              )}
            </select>
          </label>
          <div className="search">{I.search}
            <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t.searchPlaceholder} />
          </div>
          <button className="icon-btn" aria-label={resolvedTheme === 'dark' ? t.lightMode : t.darkMode}
            onClick={() => updateSettings({ themeMode: resolvedTheme === 'dark' ? 'light' : 'dark' })}>
            {resolvedTheme === 'dark' ? I.sun : I.moon}
          </button>
        </div>

        {/* ===== Chip kategori (mobile) ===== */}
        {showStats && (
          <div className="chips">
            {(['all', 'downloading', 'done'] as View[]).map((v) => (
              <button key={v} className={`chip-nav${view === v ? ' active' : ''}`} onClick={() => setView(v)}>
                {v === 'all' ? t.all : v === 'downloading' ? t.downloading : t.done}
              </button>
            ))}
            {CATEGORIES.map((c) => (
              <button key={c} className={`chip-nav${view === c ? ' active' : ''}`} onClick={() => setView(c)}>{catLabel(t, c)}</button>
            ))}
          </div>
        )}

        <div className="content">
          {!isTauri && <span className="demo-badge mobile">{t.demoBadge}</span>}

          {view === 'settings' ? (
            <SettingsPage t={t} eff={eff} update={updateSettings} onPickFolder={pickFolder}
              onToggleNotifications={toggleNotifications} showToast={showToast} />
          ) : (
            <>
              {showStats && (
                <section className="stats">
                  <div className="stat hero">
                    <div className="s-label">{I.bolt}{t.totalSpeed}</div>
                    <div className="s-value">{speedFmt.value} <small>{speedFmt.unit}</small></div>
                    <div className="s-sub">{t.peakToday(`${fmtSpeed(peak, lang).value} ${fmtSpeed(peak, lang).unit}`)}</div>
                  </div>
                  <div className="stat">
                    <div className="s-label">{I.download}{t.statDownloading}</div>
                    <div className="s-value">{counts.downloading} <small>{t.files}</small></div>
                    <div className="s-sub">{t.activeConnections(activeConns)}</div>
                  </div>
                  <div className="stat">
                    <div className="s-label">{I.check}{t.statDoneToday}</div>
                    <div className="s-value">{doneToday.length} <small>{t.files}</small></div>
                    <div className="s-sub">{t.downloadedTotal(fmtBytes(doneTodaySize, lang))}</div>
                  </div>
                  <div className="stat">
                    <div className="s-label">{I.db}{t.statQueue}</div>
                    <div className="s-value">{counts.queued} <small>{t.files}</small></div>
                    <div className="s-sub">{t.pausedCount(counts.paused)}</div>
                  </div>
                </section>
              )}

              {(view === 'queue' || view === 'schedule') && (
                <div className="empty" style={{ marginBottom: 14, padding: '20px' }}>
                  <b>{t.scheduleSoon}</b>{t.scheduleNote}
                </div>
              )}

              <div className="list-head"><h3>{t.downloadList}</h3><span>{t.listSub(visible.length)}</span></div>
              {visible.length === 0 ? (
                <div className="empty"><b>{t.emptyList}</b>{t.emptyHint}</div>
              ) : (
                <section className="list">
                  {visible.map((d) => <DownloadCard key={d.id} d={d} {...cardProps} />)}
                </section>
              )}
            </>
          )}
        </div>
      </main>

      <button className="fab" aria-label={t.addUrl} onClick={() => setDialog('')}>{I.plus}</button>

      <nav className="bottom-nav">
        <button className={isListView && view !== 'queue' && view !== 'schedule' ? 'active' : ''} onClick={() => setView('all')}>{I.download}{t.navDownloads}</button>
        <button className={view === 'queue' ? 'active' : ''} onClick={() => setView('queue')}>{I.list}{t.queue}</button>
        <button className={view === 'schedule' ? 'active' : ''} onClick={() => setView('schedule')}>{I.clock}{t.schedule}</button>
        <button className={view === 'settings' ? 'active' : ''} onClick={() => setView('settings')}>{I.gear}{t.settings}</button>
      </nav>

      {dialog !== null && (
        <AddDialog t={t} initialUrl={dialog} defaultConnections={eff.defaultConnections}
          onClose={() => setDialog(null)}
          onSubmit={(url, filename, conn, startNow) => { setDialog(null); void addDownload(url, filename, conn, startNow); }} />
      )}

      {deleteId && (
        <div className="overlay" onClick={() => setDeleteId(null)}>
          <div className="dialog" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()} style={{ width: 'min(420px,100%)' }}>
            <h3>{t.deleteTitle}</h3>
            <p className="d-sub">{downloads.find((d) => d.id === deleteId)?.filename}</p>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <button className="btn" onClick={() => removeOne(deleteId, false)}>{t.deleteListOnly}</button>
              <button className="btn danger" onClick={() => removeOne(deleteId, true)}>{t.deleteWithFile}</button>
              <button className="btn" onClick={() => setDeleteId(null)}>{t.cancel}</button>
            </div>
          </div>
        </div>
      )}

      {clipUrl && (
        <div className="banner">
          <span className="b-text">{t.clipboardDetected} {clipUrl}</span>
          <button className="btn primary" onClick={() => { setDialog(clipUrl); setClipUrl(null); }}>{t.add}</button>
          <button className="btn" onClick={() => setClipUrl(null)}>{t.ignore}</button>
        </div>
      )}
      {toast && !clipUrl && <div className="banner"><span className="b-text">{toast}</span></div>}
    </div>
  );
}

/* ================= Kartu download ================= */
function DownloadCard({ d, t, lang, onPause, onResume, onFolder, onDelete }: {
  d: Download; t: Dict; lang: 'id' | 'en';
  onPause: (d: Download) => void; onResume: (d: Download) => void;
  onFolder: (d: Download) => void; onDelete: (id: string) => void;
}) {
  const pct = pctOf(d);
  const segs = d.segments.length > 0
    ? d.segments.map((s) => ({
        grow: Math.max(s.end - s.start, 1),
        fill: s.end > s.start ? Math.min(100, (s.downloaded / (s.end - s.start)) * 100) : 0,
      }))
    : [{ grow: 1, fill: pct }];
  const eta = d.total && d.speedBps > 0 ? fmtEta((d.total - d.downloaded) / d.speedBps, lang) : null;
  const sizeText = d.total
    ? (d.status === 'done' ? fmtBytes(d.total, lang) : `${fmtBytes(d.downloaded, lang)} / ${fmtBytes(d.total, lang)}`)
    : fmtBytes(d.downloaded, lang);
  const meta = `${sizeText} · ${t.from} ${hostFromUrl(d.url)} · IDDM/${d.category}`;

  return (
    <article className={`card ${d.status}`}>
      <div className={`file-tile tile-${d.category}`}>{CAT_ICON[d.category]}</div>
      <div className="card-main">
        <div className="file-name" title={d.filename}>{d.filename}</div>
        <div className="file-meta" title={d.dir}>{meta}</div>
        <div className="segments" role="img" aria-label={`${pct}%`}>
          {segs.map((s, i) => (
            <div key={i} className="seg" style={{ flexGrow: s.grow }}><i style={{ width: `${s.fill}%` }} /></div>
          ))}
        </div>
        {d.status === 'downloading' && <div className="seg-note"><b>{d.connections} {lang === 'id' ? 'koneksi' : 'connections'}</b> — {t.segNote(d.connections).split(' ').slice(2).join(' ')}</div>}
        {d.status === 'paused' && <div className="seg-note">{t.segNotePaused}</div>}
        {d.status === 'error' && d.error && <div className="seg-note err">{d.error}</div>}
      </div>
      <div className="card-side">
        {d.status === 'downloading' && (
          <>
            <div className="pct">{pct}<small>%</small></div>
            <div className="speed">{fmtSpeed(d.speedBps, lang).value} {fmtSpeed(d.speedBps, lang).unit}</div>
            {eta && <div className="eta">{t.etaLeft(eta)}</div>}
          </>
        )}
        {d.status === 'paused' && (<><div className="pct">{pct}<small>%</small></div><span className="chip paused">{t.statusPaused}</span></>)}
        {d.status === 'queued' && (<><span className="chip queued">{t.statusQueued}</span><div className="eta">{t.queueAuto}</div></>)}
        {d.status === 'done' && (
          <>
            <span className="chip done">{t.statusDone}</span>
            {d.finishedAt && <div className="eta">{new Date(d.finishedAt).toLocaleTimeString(lang === 'id' ? 'id-ID' : 'en-US', { hour: '2-digit', minute: '2-digit' })}</div>}
          </>
        )}
        {d.status === 'error' && (<><div className="pct">{pct}<small>%</small></div><span className="chip error">{t.statusError}</span></>)}
        <div className="card-actions">
          {d.status === 'downloading'
            ? <button className="mini-btn" aria-label={t.pause} title={t.pause} onClick={() => onPause(d)}>{I.pause}</button>
            : d.status === 'done'
              ? <button className="mini-btn" aria-label={t.openFolder} title={t.openFolder} onClick={() => onFolder(d)}>{I.folder}</button>
              : <button className="mini-btn" aria-label={d.status === 'error' ? t.retry : t.resume} title={d.status === 'error' ? t.retry : t.resume} onClick={() => onResume(d)}>{I.play}</button>}
          <button className="mini-btn" aria-label={t.remove} title={t.remove} onClick={() => onDelete(d.id)}>{I.x}</button>
        </div>
      </div>
    </article>
  );
}

/* ================= Dialog Tambah ================= */
function AddDialog({ t, initialUrl, defaultConnections, onClose, onSubmit }: {
  t: Dict; initialUrl: string; defaultConnections: number;
  onClose: () => void;
  onSubmit: (url: string, filename: string | null, connections: number, startNow: boolean) => void;
}) {
  const [url, setUrl] = useState(initialUrl);
  const [filename, setFilename] = useState('');
  const [conn, setConn] = useState(defaultConnections);
  const [error, setError] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    addEventListener('keydown', onKey);
    return () => removeEventListener('keydown', onKey);
  }, [onClose]);

  const valid = /^https?:\/\/\S+$/i.test(url.trim());
  const autoName = valid ? filenameFromUrl(url.trim()) : '';
  const category = categoryFromName(filename.trim() || autoName || 'file');

  const submit = (startNow: boolean) => {
    if (!valid) { setError(true); return; }
    onSubmit(url.trim(), filename.trim() || null, conn, startNow);
  };

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label={t.dialogTitle} onClick={(e) => e.stopPropagation()}>
        <h3>{I.logo}{t.dialogTitle}</h3>
        <p className="d-sub">{t.dialogSub}</p>
        <div className="field">
          <label htmlFor="f-url">{t.urlLabel}</label>
          <input id="f-url" type="url" autoFocus value={url} placeholder="https://…"
            onChange={(e) => { setUrl(e.target.value); setError(false); }} />
          {error && <div className="err-text">{t.urlInvalid}</div>}
        </div>
        <div className="field">
          <label htmlFor="f-name">{t.filenameLabel}</label>
          <input id="f-name" type="text" value={filename} placeholder={autoName || t.filenameAuto}
            onChange={(e) => setFilename(e.target.value)} />
        </div>
        <div className="field">
          <label>{t.detectedCategory}</label>
          <div className="detect-box">
            <span className={`chip queued`}>{catLabel(t, category)}</span>
            <span className="folder">{t.targetFolder}: IDDM/{category}</span>
          </div>
        </div>
        <div className="field">
          <label>{t.connections}</label>
          <div className="conn-pick">
            {[4, 8, 16, 32].map((n) => (
              <button key={n} type="button" className={conn === n ? 'sel' : ''} onClick={() => setConn(n)}>{n}</button>
            ))}
          </div>
        </div>
        <div className="dialog-actions">
          <button className="btn" onClick={() => submit(false)}>{t.queueBtn}</button>
          <button className="btn primary" onClick={() => submit(true)}>{t.startBtn}</button>
        </div>
      </div>
    </div>
  );
}

/* ================= Pengaturan ================= */
function SettingsPage({ t, eff, update, onPickFolder, onToggleNotifications, showToast }: {
  t: Dict; eff: Settings;
  update: (patch: Partial<Settings>) => void;
  onPickFolder: () => void;
  onToggleNotifications: (on: boolean) => void;
  showToast: (msg: string) => void;
}) {
  const preset = ACCENT_PRESETS.find((p) => p.hex === eff.accent.toLowerCase());
  const [logPath, setLogPath] = useState('');
  useEffect(() => {
    if (!isTauri) { setLogPath('iddm.log'); return; }
    invoke<{ path: string; text: string }>('get_log')
      .then((l) => setLogPath(l.path))
      .catch(() => { /* path tetap kosong */ });
  }, []);
  const copyLog = async () => {
    try {
      const text = isTauri
        ? (await invoke<{ path: string; text: string }>('get_log')).text
        : '2026-12-23 09:11:03 UTC [INFO] IDDM mulai (mode demo)';
      if (!text.trim()) { showToast(t.logEmpty); return; }
      if (isTauri) {
        const { writeText } = await import('@tauri-apps/plugin-clipboard-manager');
        await writeText(text);
      } else {
        await navigator.clipboard.writeText(text);
      }
      showToast(t.logCopied);
    } catch (e) { showToast(t.errorGeneric(String(e))); }
  };
  return (
    <div className="settings">
      <section className="set-card">
        <h3>{t.setGeneral}</h3>
        <div className="field" style={{ marginBottom: 4 }}>
          <label htmlFor="s-root">{t.downloadRoot}</label>
          <div className="root-row">
            <input id="s-root" type="text" key={eff.downloadRoot} defaultValue={eff.downloadRoot}
              onBlur={(e) => { if (e.target.value.trim()) update({ downloadRoot: e.target.value.trim() }); }} />
            {isTauri && <button className="btn" onClick={onPickFolder}>{I.folder}{t.pickFolder}</button>}
          </div>
          <div className="hint">{t.downloadRootHint}</div>
        </div>
        <div className="set-row">
          <div className="grow"><div className="t">{t.defaultConnections}</div></div>
          <div className="seg-ctl">
            {[4, 8, 16, 32].map((n) => (
              <button key={n} className={eff.defaultConnections === n ? 'sel' : ''}
                onClick={() => update({ defaultConnections: n })}>{n}</button>
            ))}
          </div>
        </div>
        <div className="set-row">
          <div className="grow"><div className="t">{t.maxConcurrent}</div></div>
          <div className="seg-ctl">
            {[1, 2, 3, 4, 5].map((n) => (
              <button key={n} className={eff.maxConcurrent === n ? 'sel' : ''}
                onClick={() => update({ maxConcurrent: n })}>{n}</button>
            ))}
          </div>
        </div>
        <div className="set-row">
          <div className="grow">
            <div className="t">{t.speedLimitGlobal}</div>
            <div className="d">{t.speedLimitHint}</div>
          </div>
          <div className="num-input">
            <input type="number" min="0" step="128" key={eff.speedLimitBps}
              defaultValue={Math.round(eff.speedLimitBps / 1024)}
              onBlur={(e) => update({ speedLimitBps: Math.max(0, Math.floor(Number(e.target.value) || 0)) * 1024 })}
              onKeyDown={(e) => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }} />
          </div>
        </div>
      </section>

      <section className="set-card">
        <h3>{t.setAppearance}</h3>
        <div className="set-row" style={{ borderTop: 0, paddingTop: 0 }}>
          <div className="grow"><div className="t">{t.themeMode}</div></div>
          <div className="seg-ctl">
            {([['light', t.themeLight], ['dark', t.themeDark], ['system', t.themeSystem]] as const).map(([mode, label]) => (
              <button key={mode} className={eff.themeMode === mode ? 'sel' : ''}
                onClick={() => update({ themeMode: mode })}>{label}</button>
            ))}
          </div>
        </div>
        <div className="set-row">
          <div className="grow">
            <div className="t">{t.accentColor}</div>
            <div className="d">{preset ? t.accentNames[preset.key] : t.accentCustom} · {eff.accent}</div>
          </div>
          <div className="swatches">
            {ACCENT_PRESETS.map((p) => (
              <button key={p.key} className={`swatch${preset?.key === p.key ? ' sel' : ''}`}
                style={{ background: p.hex }} aria-label={t.accentNames[p.key]} title={t.accentNames[p.key]}
                onClick={() => update({ accent: p.hex })}>
                {preset?.key === p.key && I.check}
              </button>
            ))}
            <label className={`swatch custom${!preset ? ' sel' : ''}`} title={t.accentCustom} aria-label={t.accentCustom}>
              {!preset && I.check}
              <input type="color" value={/^#[0-9a-f]{6}$/i.test(eff.accent) ? eff.accent : '#0b82ff'}
                onChange={(e) => update({ accent: e.target.value })} />
            </label>
          </div>
        </div>
      </section>

      <section className="set-card">
        <h3>{t.setLanguageOther}</h3>
        <div className="set-row" style={{ borderTop: 0, paddingTop: 0 }}>
          <div className="grow"><div className="t">{t.language}</div></div>
          <div className="seg-ctl">
            <button className={eff.language === 'id' ? 'sel' : ''} onClick={() => update({ language: 'id' })}>Bahasa Indonesia</button>
            <button className={eff.language === 'en' ? 'sel' : ''} onClick={() => update({ language: 'en' })}>English</button>
          </div>
        </div>
        <div className="set-row">
          <div className="grow">
            <div className="t">{t.clipboardWatch}</div>
            <div className="d">{t.clipboardWatchHint}</div>
          </div>
          <button className={`switch${eff.clipboardWatch ? ' on' : ''}`} role="switch" aria-checked={eff.clipboardWatch}
            aria-label={t.clipboardWatch} onClick={() => update({ clipboardWatch: !eff.clipboardWatch })}><i /></button>
        </div>
        <div className="set-row">
          <div className="grow">
            <div className="t">{t.notifications}</div>
            <div className="d">{t.notificationsHint}</div>
          </div>
          <button className={`switch${eff.notifications ? ' on' : ''}`} role="switch" aria-checked={eff.notifications}
            aria-label={t.notifications} onClick={() => onToggleNotifications(!eff.notifications)}><i /></button>
        </div>
        <div className="hint" style={{ fontSize: 12, color: 'var(--muted)', marginTop: 10 }}>{t.savedAuto}</div>
      </section>

      <section className="set-card">
        <h3>{t.setLog}</h3>
        <div className="set-row" style={{ borderTop: 0, paddingTop: 0 }}>
          <div className="grow">
            <div className="d">{t.logHint}</div>
            {logPath && <div className="d" style={{ marginTop: 4, wordBreak: 'break-all' }}>{logPath}</div>}
          </div>
          <button className="btn" onClick={copyLog}>{I.copy}{t.copyLog}</button>
        </div>
      </section>
    </div>
  );
}
