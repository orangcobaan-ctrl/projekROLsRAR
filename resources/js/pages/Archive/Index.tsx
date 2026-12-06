import { useState } from 'react';

interface PageProps {
    maxUploadMb: number;
    maxUploadFiles: number;
    maxEntries: number;
    maxDecompressedMb: number;
}

interface ArchiveEntry {
    name: string;
    size: number;
    compressed_size: number;
    is_dir: boolean;
    is_encrypted: boolean;
    ratio_percent: number;
}

interface ArchiveSummary {
    format: string;
    entries: ArchiveEntry[];
    total_uncompressed_size: number;
    archive_size: number;
    file_count: number;
    ratio_percent: number;
}

interface CompressResult {
    filename: string;
    originalSize: number;
    archiveSize: number;
    ratioPercent: number;
    fileCount: number;
}

const HERO_SLIDES = [
    {
        id: 'zip',
        title: 'ZIP',
        subtitle: 'Multi-berkas & Sandi',
        badgeBg: 'bg-[#E0F2FE]',
    },
    {
        id: 'tar',
        title: 'TAR.XZ',
        subtitle: 'Kompresi Maksimal',
        badgeBg: 'bg-[#D9F9E6]',
    },
    {
        id: 'zst',
        title: 'ZST / 7z',
        subtitle: 'Cepat & Inspeksi',
        badgeBg: 'bg-[#EDE9FE]',
    },
];

type LimitModeKey = 'demo' | 'half' | 'full';

const LIMIT_MODES: {
    key: LimitModeKey;
    label: string;
    sizeLabel: string;
    bytes: number;
    rule: string;
}[] = [
    {
        key: 'demo',
        label: 'Demo',
        sizeLabel: '20 MB',
        bytes: 20 * 1024 * 1024,
        rule: 'Mode Demo (maks 20 MB): Cocok untuk hosting gratis seperti Render (RAM 512 MB). Proses ringan dan aman agar server tidak kehabisan memori.',
    },
    {
        key: 'half',
        label: 'Half',
        sizeLabel: '2 GB',
        bytes: 2 * 1024 * 1024 * 1024,
        rule: 'Mode Half (maks 2 GB): Untuk penggunaan lokal atau server dengan RAM menengah (minimal 4 GB RAM). Mendukung kompresi berkas berukuran besar.',
    },
    {
        key: 'full',
        label: 'Full',
        sizeLabel: '50 GB',
        bytes: 50 * 1024 * 1024 * 1024,
        rule: 'Mode Full (maks 50 GB): Hanya untuk mesin lokal/server berkapasitas besar. Pastikan RAM dan ruang disk mencukupi karena pemrosesan dilakukan di memori.',
    },
];

const FOLDER_FORMATS = [
    { value: 'zip', label: 'ZIP (.zip)', hint: 'Multi-berkas & Sandi', iconBg: 'bg-[#E0F2FE]' },
    { value: 'tar.gz', label: 'TAR.GZ (.tar.gz)', hint: 'GZIP Standar', iconBg: 'bg-[#D9F9E6]' },
    { value: 'tar.xz', label: 'TAR.XZ (.tar.xz)', hint: 'LZMA2 Kompresi Tinggi', iconBg: 'bg-[#EDE9FE]' },
    { value: 'tar.zst', label: 'TAR.ZST (.tar.zst)', hint: 'Zstandard Cepat', iconBg: 'bg-[#FFE4E8]' },
    { value: 'tar.br', label: 'TAR.BR (.tar.br)', hint: 'Brotli Web', iconBg: 'bg-[#E0F2FE]' },
    { value: 'lzh', label: 'LZH (.lzh)', hint: 'Arsip LZH/LHA', iconBg: 'bg-[#D9F9E6]' },
];

const FORMAT_OPTIONS = [
    { value: 'zip', label: 'ZIP (.zip) — Multi-berkas & Sandi' },
    { value: 'tar.gz', label: 'TAR.GZ (.tar.gz) — Arsip GZIP' },
    { value: 'tar.xz', label: 'TAR.XZ (.tar.xz) — Arsip LZMA2 (Kompresi Tinggi)' },
    { value: 'tar.bz2', label: 'TAR.BZ2 (.tar.bz2) — Arsip Bzip2' },
    { value: 'tar.zst', label: 'TAR.ZST (.tar.zst) — Arsip Zstandard' },
    { value: 'tar.br', label: 'TAR.BR (.tar.br) — Arsip Brotli' },
    { value: 'tar.lz4', label: 'TAR.LZ4 (.tar.lz4) — Arsip LZ4 (Sangat Cepat)' },
    { value: 'tar.sz', label: 'TAR.SZ (.tar.sz) — Arsip Snappy' },
    { value: 'tar', label: 'TAR (.tar) — Arsip Tanpa Kompresi' },
    { value: 'lzh', label: 'LZH (.lzh) — Arsip LZH/LHA' },
    { value: 'gz', label: 'GZIP (.gz) — 1 Berkas (Otomatis .tar.gz jika >1)' },
    { value: 'xz', label: 'XZ (.xz) — 1 Berkas (Otomatis .tar.xz jika >1)' },
    { value: 'bz2', label: 'Bzip2 (.bz2) — 1 Berkas (Otomatis .tar.bz2 jika >1)' },
    { value: 'zst', label: 'Zstandard (.zst) — 1 Berkas (Otomatis .tar.zst jika >1)' },
    { value: 'br', label: 'Brotli (.br) — 1 Berkas (Otomatis .tar.br jika >1)' },
    { value: 'lz4', label: 'LZ4 (.lz4) — 1 Berkas (Otomatis .tar.lz4 jika >1)' },
    { value: 'sz', label: 'Snappy (.sz) — 1 Berkas (Otomatis .tar.sz jika >1)' },
];

function describeLevel(level: number): string {
    if (level === 0) return 'Level 0 · Tanpa kompresi';
    if (level <= 3) return `Level ${level} · Cepat`;
    if (level <= 6) return `Level ${level} · Seimbang`;
    return `Level ${level} · Ukuran terkecil`;
}

function getCsrfToken(): string {
    return document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') ?? '';
}

function formatBytes(bytes: number): string {
    if (bytes === 0) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB'];
    const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    const value = bytes / 1024 ** index;
    return `${value.toFixed(index === 0 ? 0 : 2)} ${units[index]}`;
}

function triggerDownload(blob: Blob, filename: string): void {
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

async function parseErrorMessage(response: Response): Promise<string> {
    try {
        const data = (await response.json()) as { error?: string; message?: string };
        return data.error ?? data.message ?? `Permintaan gagal (${response.status})`;
    } catch {
        return `Permintaan gagal (${response.status})`;
    }
}

export default function ArchiveIndex({
    maxUploadFiles,
    maxEntries,
    maxDecompressedMb,
}: PageProps) {
    const [tab, setTab] = useState<'compress' | 'inspect'>('compress');
    const [heroIndex, setHeroIndex] = useState(0);
    const [limitMode, setLimitMode] = useState<LimitModeKey>('demo');
    const [openRuleMode, setOpenRuleMode] = useState<LimitModeKey | null>(null);

    const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
    const [isDraggingCompress, setIsDraggingCompress] = useState(false);
    const [outputFormat, setOutputFormat] = useState('zip');
    const [outputName, setOutputName] = useState('');
    const [compressionLevel, setCompressionLevel] = useState(6);
    const [compressPassword, setCompressPassword] = useState('');
    const [compressing, setCompressing] = useState(false);
    const [compressError, setCompressError] = useState<string | null>(null);
    const [compressResult, setCompressResult] = useState<CompressResult | null>(null);

    const [zipFile, setZipFile] = useState<File | null>(null);
    const [isDraggingInspect, setIsDraggingInspect] = useState(false);
    const [inspecting, setInspecting] = useState(false);
    const [inspectError, setInspectError] = useState<string | null>(null);
    const [summary, setSummary] = useState<ArchiveSummary | null>(null);
    const [extractPassword, setExtractPassword] = useState('');
    const [extractingName, setExtractingName] = useState<string | null>(null);
    const [extractError, setExtractError] = useState<string | null>(null);

    const activeLimit = LIMIT_MODES.find((m) => m.key === limitMode) ?? LIMIT_MODES[0];
    const totalSelectedBytes = selectedFiles.reduce((acc, file) => acc + file.size, 0);
    const quotaPercent = Math.min(100, Math.round((totalSelectedBytes / activeLimit.bytes) * 100));
    const maxUploadLabel = activeLimit.sizeLabel;
    const maxDecompressedLabel =
        maxDecompressedMb >= 1024 ? `${maxDecompressedMb / 1024} GB` : `${maxDecompressedMb} MB`;

    function handleAddFiles(fileList: FileList | null) {
        if (!fileList) return;
        setCompressError(null);
        setCompressResult(null);
        const incoming = Array.from(fileList);
        setSelectedFiles((prev) => [...prev, ...incoming].slice(0, maxUploadFiles));
    }

    function handleRemoveFile(index: number) {
        setSelectedFiles((prev) => prev.filter((_, i) => i !== index));
    }

    function handleSelectArchive(file: File | null) {
        setZipFile(file);
        setSummary(null);
        setInspectError(null);
        setExtractError(null);
    }

    async function handleCompress(event?: React.FormEvent) {
        event?.preventDefault();
        if (selectedFiles.length === 0) {
            setCompressError('Pilih minimal satu berkas terlebih dahulu.');
            return;
        }
        if (totalSelectedBytes > activeLimit.bytes) {
            setCompressError(
                `Total ukuran berkas (${formatBytes(totalSelectedBytes)}) melebihi batas mode ${activeLimit.label} (${activeLimit.sizeLabel}).`,
            );
            return;
        }

        setCompressing(true);
        setCompressError(null);
        setCompressResult(null);

        try {
            const formData = new FormData();
            for (const file of selectedFiles) {
                formData.append('files[]', file);
            }
            formData.append('format', outputFormat);
            formData.append('level', String(compressionLevel));
            formData.append('limit_mode', limitMode);
            if (outputName.trim() !== '') {
                formData.append('output_name', outputName.trim());
            }
            if (outputFormat === 'zip' && compressPassword.trim() !== '') {
                formData.append('password', compressPassword);
            }

            const response = await fetch('/compress', {
                method: 'POST',
                headers: {
                    'X-CSRF-TOKEN': getCsrfToken(),
                },
                body: formData,
            });

            if (!response.ok) {
                setCompressError(await parseErrorMessage(response));
                return;
            }

            const filename = response.headers.get('x-archive-filename') ?? `rolsrar.${outputFormat}`;
            const originalSize = Number(response.headers.get('x-original-size') ?? totalSelectedBytes);
            const archiveSize = Number(response.headers.get('x-archive-size') ?? 0);
            const ratioPercent = Number(response.headers.get('x-compression-ratio') ?? 100);
            const fileCount = Number(response.headers.get('x-file-count') ?? selectedFiles.length);

            const blob = await response.blob();
            triggerDownload(blob, filename);

            setCompressResult({
                filename,
                originalSize,
                archiveSize: archiveSize || blob.size,
                ratioPercent,
                fileCount,
            });
        } catch {
            setCompressError('Terjadi kesalahan jaringan saat mengompresi berkas.');
        } finally {
            setCompressing(false);
        }
    }

    async function handleInspect(event?: React.FormEvent) {
        event?.preventDefault();
        if (!zipFile) {
            setInspectError('Pilih berkas arsip terlebih dahulu.');
            return;
        }
        if (zipFile.size > activeLimit.bytes) {
            setInspectError(
                `Ukuran arsip (${formatBytes(zipFile.size)}) melebihi batas mode ${activeLimit.label} (${activeLimit.sizeLabel}).`,
            );
            return;
        }

        setInspecting(true);
        setInspectError(null);
        setExtractError(null);
        setSummary(null);

        try {
            const formData = new FormData();
            formData.append('archive', zipFile);
            formData.append('limit_mode', limitMode);

            const response = await fetch('/inspect', {
                method: 'POST',
                headers: {
                    'X-CSRF-TOKEN': getCsrfToken(),
                },
                body: formData,
            });

            if (!response.ok) {
                setInspectError(await parseErrorMessage(response));
                return;
            }

            const data = (await response.json()) as ArchiveSummary;
            setSummary(data);
        } catch {
            setInspectError('Terjadi kesalahan jaringan saat membaca arsip.');
        } finally {
            setInspecting(false);
        }
    }

    async function handleExtract(entryName: string) {
        if (!zipFile) return;

        setExtractingName(entryName);
        setExtractError(null);

        try {
            const formData = new FormData();
            formData.append('archive', zipFile);
            formData.append('entry_name', entryName);
            formData.append('limit_mode', limitMode);
            if (extractPassword.trim() !== '') {
                formData.append('password', extractPassword);
            }

            const response = await fetch('/extract', {
                method: 'POST',
                headers: {
                    'X-CSRF-TOKEN': getCsrfToken(),
                },
                body: formData,
            });

            if (!response.ok) {
                setExtractError(await parseErrorMessage(response));
                return;
            }

            const blob = await response.blob();
            const filename = entryName.split('/').pop() || 'ekstrak.bin';
            triggerDownload(blob, filename);
        } catch {
            setExtractError('Terjadi kesalahan jaringan saat mengekstrak entri.');
        } finally {
            setExtractingName(null);
        }
    }

    const savedPercent = compressResult
        ? Math.max(0, Math.round((100 - compressResult.ratioPercent) * 10) / 10)
        : summary
          ? Math.max(0, Math.round((100 - summary.ratio_percent) * 10) / 10)
          : 0;

    const gaugeRatio =
        tab === 'compress'
            ? compressResult
                ? compressResult.ratioPercent
                : quotaPercent
            : summary
              ? summary.ratio_percent
              : 0;

    return (
        <div className="min-h-screen overflow-x-hidden bg-[#F4F4F0] text-neutral-900">
            <header className="bg-neutral-950 text-white">
                <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-2.5 px-4 py-3.5 sm:px-6 lg:px-8 2xl:max-w-[1440px]">
                    <div className="flex items-center gap-2.5">
                        <span className="text-base font-bold tracking-tight text-white">ROlsRAR</span>
                        <span className="hidden text-xs text-neutral-400 sm:inline">
                            &middot; OxiArc Pure Rust
                        </span>
                    </div>

                    <div className="inline-flex rounded-full border border-white/15 bg-neutral-900 p-1">
                        <button
                            type="button"
                            onClick={() => setTab('compress')}
                            className={`rounded-full px-3 py-1 text-[11px] font-medium transition sm:px-3.5 sm:text-xs ${
                                tab === 'compress'
                                    ? 'bg-white text-neutral-950'
                                    : 'text-neutral-300 hover:text-white'
                            }`}
                        >
                            Kompres Berkas
                        </button>
                        <button
                            type="button"
                            onClick={() => setTab('inspect')}
                            className={`rounded-full px-3 py-1 text-[11px] font-medium transition sm:px-3.5 sm:text-xs ${
                                tab === 'inspect'
                                    ? 'bg-white text-neutral-950'
                                    : 'text-neutral-300 hover:text-white'
                            }`}
                        >
                            Lihat Isi &amp; Ekstrak
                        </button>
                    </div>
                </div>
            </header>

            <section className="relative overflow-hidden border-b border-neutral-200 bg-gradient-to-b from-white via-[#F8FAFC] to-[#F4F4F0]">
                <div className="mx-auto flex max-w-5xl flex-col items-center px-4 pt-8 pb-10 text-center sm:px-6 sm:pt-10 sm:pb-12 lg:px-8">
                    <span className="inline-block rounded-full bg-[#D9F9E6] px-3.5 py-1 text-[11px] font-semibold text-neutral-900">
                        13 Format Arsip &middot; OxiArc Pure Rust
                    </span>

                    <div className="mt-7 flex items-center justify-center gap-2 sm:mt-8 sm:gap-6 lg:gap-8">
                        {([-1, 0, 1] as const).map((offset) => {
                            const idx = (heroIndex + offset + HERO_SLIDES.length) % HERO_SLIDES.length;
                            const slide = HERO_SLIDES[idx];
                            const isCenter = offset === 0;
                            return (
                                <button
                                    key={slide.id}
                                    type="button"
                                    onClick={() => setHeroIndex(idx)}
                                    className={`flex flex-col items-center justify-center rounded-2xl transition-all sm:rounded-3xl ${
                                        isCenter
                                            ? 'z-10 h-32 w-32 bg-white shadow-2xl shadow-neutral-900/10 sm:h-44 sm:w-44 lg:h-48 lg:w-48'
                                            : offset === -1
                                              ? 'h-24 w-24 -rotate-6 bg-white/70 opacity-85 shadow-lg shadow-neutral-900/5 backdrop-blur-md hover:opacity-100 sm:h-32 sm:w-32 lg:h-36 lg:w-36'
                                              : 'h-24 w-24 rotate-6 bg-white/70 opacity-85 shadow-lg shadow-neutral-900/5 backdrop-blur-md hover:opacity-100 sm:h-32 sm:w-32 lg:h-36 lg:w-36'
                                    }`}
                                >
                                    <span
                                        className={`mb-1.5 inline-flex h-10 w-10 items-center justify-center rounded-xl sm:mb-2 sm:h-12 sm:w-12 sm:rounded-2xl ${slide.badgeBg} text-neutral-950`}
                                    >
                                        <svg
                                            className="h-5 w-5 sm:h-6 sm:w-6"
                                            fill="none"
                                            viewBox="0 0 24 24"
                                            strokeWidth={1.8}
                                            stroke="currentColor"
                                        >
                                            <path
                                                strokeLinecap="round"
                                                strokeLinejoin="round"
                                                d="M20.25 7.5l-.625 10.632a2.25 2.25 0 01-2.247 2.118H6.622a2.25 2.25 0 01-2.247-2.118L3.75 7.5M10 11.25h4M3.375 7.5h17.25c.621 0 1.125-.504 1.125-1.125v-1.5c0-.621-.504-1.125-1.125-1.125H3.375c-.621 0-1.125.504-1.125 1.125v1.5c0 .621.504 1.125 1.125 1.125z"
                                            />
                                        </svg>
                                    </span>
                                    <span className="text-xs font-bold text-neutral-950 sm:text-sm">{slide.title}</span>
                                    {isCenter && (
                                        <span className="mt-0.5 px-1 text-[10px] text-neutral-500 sm:text-[11px]">
                                            {slide.subtitle}
                                        </span>
                                    )}
                                </button>
                            );
                        })}
                    </div>

                    <div className="mt-5 flex items-center justify-center gap-2 sm:mt-6">
                        {HERO_SLIDES.map((slide, idx) => (
                            <button
                                key={slide.id}
                                type="button"
                                aria-label={`Pilih ${slide.title}`}
                                onClick={() => setHeroIndex(idx)}
                                className={`h-2 rounded-full transition-all ${
                                    heroIndex === idx
                                        ? 'w-7 bg-neutral-950'
                                        : 'w-2 bg-neutral-300 hover:bg-neutral-500'
                                }`}
                            />
                        ))}
                    </div>

                    <h1 className="mt-6 max-w-2xl text-2xl leading-tight font-bold tracking-tight text-neutral-950 sm:mt-7 sm:text-4xl lg:text-5xl">
                        Kompres, atur ukuran, dan ekstrak arsip dalam satu tempat.
                    </h1>
                    <p className="mt-3 max-w-xl text-xs leading-relaxed text-neutral-600 sm:text-sm">
                        Dukung ZIP, TAR.GZ, TAR.XZ, Zstandard, Brotli, LZH, hingga inspeksi 7z, CAB, dan ISO 9660 dengan
                        perlindungan zip slip &amp; zip bomb.
                    </p>
                    <div className="mt-5 flex w-full flex-col justify-center gap-2.5 sm:w-auto sm:flex-row sm:gap-3">
                        <button
                            type="button"
                            onClick={() => {
                                setTab('compress');
                                document.getElementById('dashboard-main')?.scrollIntoView({ behavior: 'smooth' });
                            }}
                            className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-neutral-950 px-5 py-2.5 text-xs font-semibold text-white transition hover:bg-neutral-800 sm:w-auto"
                        >
                            <span>Mulai Kompres</span>
                            <span aria-hidden>&rarr;</span>
                        </button>
                        <button
                            type="button"
                            onClick={() => {
                                setTab('inspect');
                                document.getElementById('dashboard-main')?.scrollIntoView({ behavior: 'smooth' });
                            }}
                            className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-white px-5 py-2.5 text-xs font-semibold text-neutral-900 shadow-sm transition hover:bg-neutral-100 sm:w-auto"
                        >
                            <span>Periksa Isi Arsip</span>
                        </button>
                    </div>
                </div>
            </section>

            <main
                id="dashboard-main"
                className="mx-auto grid max-w-7xl gap-5 px-4 py-6 sm:px-6 sm:py-7 lg:grid-cols-12 lg:items-stretch lg:gap-6 lg:px-8 2xl:max-w-[1440px]"
            >
                <div className="flex min-w-0 flex-col gap-5 lg:col-span-8 lg:gap-6 2xl:col-span-9">
                    <section className="rounded-2xl border border-neutral-200 bg-white p-5">
                        <div className="mb-4 flex items-center justify-between">
                            <h2 className="text-sm font-semibold text-neutral-950">Kategori &amp; Preset</h2>
                            <span className="text-xs font-medium text-neutral-500">13 Format OxiArc</span>
                        </div>

                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                            <button
                                type="button"
                                onClick={() => {
                                    setTab('compress');
                                    setOutputFormat('zip');
                                    setCompressionLevel(6);
                                }}
                                className="group flex flex-col justify-between rounded-xl border border-neutral-900 bg-[#D9F9E6] p-3.5 text-left transition hover:-translate-y-0.5"
                            >
                                <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-lg bg-white text-neutral-950">
                                    <svg
                                        className="h-5 w-5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M20.25 7.5l-.625 10.632a2.25 2.25 0 01-2.247 2.118H6.622a2.25 2.25 0 01-2.247-2.118L3.75 7.5M10 11.25h4M3.375 7.5h17.25c.621 0 1.125-.504 1.125-1.125v-1.5c0-.621-.504-1.125-1.125-1.125H3.375c-.621 0-1.125.504-1.125 1.125v1.5c0 .621.504 1.125 1.125 1.125z"
                                        />
                                    </svg>
                                </div>
                                <div className="flex items-end justify-between">
                                    <div>
                                        <div className="text-xs font-semibold text-neutral-950">Kompres ZIP</div>
                                        <div className="text-[11px] text-neutral-700">Seimbang &middot; Lv 6</div>
                                    </div>
                                    <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[11px] font-bold text-neutral-950">
                                        &rsaquo;
                                    </span>
                                </div>
                            </button>

                            <button
                                type="button"
                                onClick={() => {
                                    setTab('compress');
                                    setOutputFormat('tar.xz');
                                    setCompressionLevel(9);
                                }}
                                className="group flex flex-col justify-between rounded-xl border border-neutral-900 bg-[#E0F2FE] p-3.5 text-left transition hover:-translate-y-0.5"
                            >
                                <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-lg bg-white text-neutral-950">
                                    <svg
                                        className="h-5 w-5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M9 9V4.5M9 9H4.5M9 9L3.75 3.75M9 15v4.5M9 15H4.5M9 15l-5.25 5.25M15 9h4.5M15 9V4.5M15 9l5.25-5.25M15 15h4.5M15 15v4.5m0-4.5l5.25 5.25"
                                        />
                                    </svg>
                                </div>
                                <div className="flex items-end justify-between">
                                    <div>
                                        <div className="text-xs font-semibold text-neutral-950">Ukuran Mini</div>
                                        <div className="text-[11px] text-neutral-700">TAR.XZ &middot; Lv 9</div>
                                    </div>
                                    <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[11px] font-bold text-neutral-950">
                                        &rsaquo;
                                    </span>
                                </div>
                            </button>

                            <button
                                type="button"
                                onClick={() => setTab('inspect')}
                                className="group flex flex-col justify-between rounded-xl border border-neutral-900 bg-[#FFE4E8] p-3.5 text-left transition hover:-translate-y-0.5"
                            >
                                <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-lg bg-white text-neutral-950">
                                    <svg
                                        className="h-5 w-5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M21 21l-5.197-5.197m0 0A7.5 7.5 0 105.196 5.196a7.5 7.5 0 0010.607 10.607z"
                                        />
                                    </svg>
                                </div>
                                <div className="flex items-end justify-between">
                                    <div>
                                        <div className="text-xs font-semibold text-neutral-950">Lihat Isi</div>
                                        <div className="text-[11px] text-neutral-700">ZIP, 7z, ISO, TAR</div>
                                    </div>
                                    <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[11px] font-bold text-neutral-950">
                                        &rsaquo;
                                    </span>
                                </div>
                            </button>

                            <button
                                type="button"
                                onClick={() => {
                                    setTab('compress');
                                    setOutputFormat('zip');
                                    document.getElementById('compress-password')?.focus();
                                }}
                                className="group flex flex-col justify-between rounded-xl border border-neutral-900 bg-[#EDE9FE] p-3.5 text-left transition hover:-translate-y-0.5"
                            >
                                <div className="mb-3 flex h-10 w-10 items-center justify-center rounded-lg bg-white text-neutral-950">
                                    <svg
                                        className="h-5 w-5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M16.5 10.5V6.75a4.5 4.5 0 10-9 0v3.75m-.75 11.25h10.5a2.25 2.25 0 002.25-2.25v-6.75a2.25 2.25 0 00-2.25-2.25H6.75a2.25 2.25 0 00-2.25 2.25v6.75a2.25 2.25 0 002.25 2.25z"
                                        />
                                    </svg>
                                </div>
                                <div className="flex items-end justify-between">
                                    <div>
                                        <div className="text-xs font-semibold text-neutral-950">Sandi ZIP</div>
                                        <div className="text-[11px] text-neutral-700">Enkripsi AES-256</div>
                                    </div>
                                    <span className="inline-flex h-5 w-5 items-center justify-center rounded-full bg-white text-[11px] font-bold text-neutral-950">
                                        &rsaquo;
                                    </span>
                                </div>
                            </button>
                        </div>
                    </section>

                    {tab === 'compress' ? (
                        <>
                            <section className="rounded-2xl border border-neutral-200 bg-white p-5">
                                <div className="mb-4 flex items-center justify-between">
                                    <h2 className="text-sm font-semibold text-neutral-950">Format Arsip Populer</h2>
                                    <span className="text-xs text-neutral-500">Klik untuk memilih</span>
                                </div>

                                <div className="grid grid-cols-2 gap-3 sm:grid-cols-3">
                                    {FOLDER_FORMATS.map((fmt) => {
                                        const active = outputFormat === fmt.value;
                                        return (
                                            <button
                                                key={fmt.value}
                                                type="button"
                                                onClick={() => setOutputFormat(fmt.value)}
                                                className={`flex items-center gap-3 rounded-xl border p-3 text-left transition ${
                                                    active
                                                        ? 'border-neutral-900 bg-[#E0F2FE]/60'
                                                        : 'border-neutral-200 bg-[#FAFAF8] hover:border-neutral-400'
                                                }`}
                                            >
                                                <span
                                                    className={`inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg ${fmt.iconBg} text-neutral-900`}
                                                >
                                                    <svg className="h-5 w-5" fill="currentColor" viewBox="0 0 20 20">
                                                        <path d="M2 6a2 2 0 012-2h5l2 2h5a2 2 0 012 2v6a2 2 0 01-2 2H4a2 2 0 01-2-2V6z" />
                                                    </svg>
                                                </span>
                                                <div className="min-w-0">
                                                    <div className="truncate text-xs font-semibold text-neutral-950">
                                                        {fmt.label}
                                                    </div>
                                                    <div className="truncate text-[11px] text-neutral-500">
                                                        {fmt.hint}
                                                    </div>
                                                </div>
                                            </button>
                                        );
                                    })}
                                </div>
                            </section>

                            <section className="flex flex-1 flex-col rounded-2xl border border-neutral-200 bg-white p-5">
                                <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
                                    <h2 className="text-sm font-semibold text-neutral-950">
                                        Daftar Berkas ({selectedFiles.length}/{maxUploadFiles})
                                    </h2>
                                    {selectedFiles.length > 0 && (
                                        <button
                                            type="button"
                                            onClick={() => setSelectedFiles([])}
                                            className="text-xs font-medium text-rose-600 hover:underline"
                                        >
                                            Kosongkan semua
                                        </button>
                                    )}
                                </div>

                                <div
                                    onDragOver={(e) => {
                                        e.preventDefault();
                                        setIsDraggingCompress(true);
                                    }}
                                    onDragLeave={() => setIsDraggingCompress(false)}
                                    onDrop={(e) => {
                                        e.preventDefault();
                                        setIsDraggingCompress(false);
                                        handleAddFiles(e.dataTransfer.files);
                                    }}
                                    className={`relative mb-4 rounded-xl border border-dashed p-6 text-center transition ${
                                        isDraggingCompress
                                            ? 'border-neutral-950 bg-[#E0F2FE]/50'
                                            : 'border-neutral-300 bg-[#FAFAF8] hover:border-neutral-500'
                                    }`}
                                >
                                    <input
                                        type="file"
                                        multiple
                                        onChange={(e) => handleAddFiles(e.target.files)}
                                        className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
                                    />
                                    <p className="text-xs font-medium text-neutral-900">
                                        Seret &amp; lepas berkas ke sini, atau klik untuk menambah berkas
                                    </p>
                                    <p className="mt-1 text-[11px] text-neutral-500">
                                        Maksimal {maxUploadFiles} berkas &middot; Total {maxUploadLabel}
                                    </p>
                                </div>

                                {compressError && (
                                    <div className="mb-4 rounded-xl border border-rose-300 bg-[#FFE4E8] px-4 py-2.5 text-xs font-medium text-rose-900">
                                        {compressError}
                                    </div>
                                )}

                                {selectedFiles.length > 0 ? (
                                    <div className="max-h-64 flex-1 overflow-x-auto overflow-y-auto rounded-xl border border-neutral-200 lg:max-h-[260px]">
                                        <table className="w-full text-left text-xs">
                                            <thead className="sticky top-0 z-10 border-b border-neutral-200 bg-[#FAFAF8] text-neutral-500">
                                                <tr>
                                                    <th className="px-4 py-2.5 font-medium">Nama Berkas</th>
                                                    <th className="px-4 py-2.5 font-medium">Ukuran</th>
                                                    <th className="px-4 py-2.5 text-right font-medium">Aksi</th>
                                                </tr>
                                            </thead>
                                            <tbody className="divide-y divide-neutral-100">
                                                {selectedFiles.map((file, index) => (
                                                    <tr key={`${file.name}-${index}`} className="hover:bg-[#FAFAF8]">
                                                        <td className="max-w-[160px] truncate px-4 py-2.5 font-medium text-neutral-900 sm:max-w-xs">
                                                            {file.name}
                                                        </td>
                                                        <td className="px-4 py-2.5 text-neutral-600">
                                                            {formatBytes(file.size)}
                                                        </td>
                                                        <td className="px-4 py-2.5 text-right">
                                                            <button
                                                                type="button"
                                                                onClick={() => handleRemoveFile(index)}
                                                                className="rounded-full bg-[#FFE4E8] px-2.5 py-0.5 text-[11px] font-medium text-neutral-900 hover:bg-rose-200"
                                                            >
                                                                Hapus
                                                            </button>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                ) : (
                                    <div className="flex flex-1 items-center justify-center py-4 text-center text-xs text-neutral-400">
                                        Belum ada berkas yang dipilih.
                                    </div>
                                )}
                            </section>
                        </>
                    ) : (
                        <section className="flex flex-1 flex-col space-y-5 rounded-2xl border border-neutral-200 bg-white p-5">
                            <div className="flex items-center justify-between">
                                <h2 className="text-sm font-semibold text-neutral-950">Isi &amp; Ekstrak Arsip</h2>
                                <span className="text-xs text-neutral-500">
                                    Maks {maxEntries} entri &middot; {maxDecompressedLabel}
                                </span>
                            </div>

                            <div
                                onDragOver={(e) => {
                                    e.preventDefault();
                                    setIsDraggingInspect(true);
                                }}
                                onDragLeave={() => setIsDraggingInspect(false)}
                                onDrop={(e) => {
                                    e.preventDefault();
                                    setIsDraggingInspect(false);
                                    handleSelectArchive(e.dataTransfer.files?.[0] ?? null);
                                }}
                                className={`relative rounded-xl border border-dashed p-6 text-center transition ${
                                    isDraggingInspect
                                        ? 'border-neutral-950 bg-[#FFE4E8]/40'
                                        : 'border-neutral-300 bg-[#FAFAF8] hover:border-neutral-500'
                                }`}
                            >
                                <input
                                    type="file"
                                    accept=".zip,.tar,.gz,.tgz,.xz,.txz,.bz2,.tbz2,.zst,.br,.lz4,.sz,.lzh,.lha,.7z,.cab,.iso"
                                    onChange={(e) => handleSelectArchive(e.target.files?.[0] ?? null)}
                                    className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
                                />
                                <p className="text-xs font-medium text-neutral-900">
                                    {zipFile
                                        ? `${zipFile.name} (${formatBytes(zipFile.size)})`
                                        : 'Seret berkas arsip ke sini, atau klik untuk memilih'}
                                </p>
                                <p className="mt-1 text-[11px] text-neutral-500">
                                    ZIP, TAR, TAR.GZ/XZ/BZ2/ZST/BR/LZ4/SZ, LZH, 7z, CAB, ISO, dan stream tunggal
                                </p>
                            </div>

                            {inspectError && (
                                <div className="rounded-xl border border-rose-300 bg-[#FFE4E8] px-4 py-2.5 text-xs font-medium text-rose-900">
                                    {inspectError}
                                </div>
                            )}

                            {extractError && (
                                <div className="rounded-xl border border-rose-300 bg-[#FFE4E8] px-4 py-2.5 text-xs font-medium text-rose-900">
                                    {extractError}
                                </div>
                            )}

                            {summary && (
                                <div className="space-y-3">
                                    <div className="flex items-center justify-between">
                                        <span className="rounded-full border border-neutral-900 bg-[#E0F2FE] px-3 py-0.5 text-[11px] font-semibold text-neutral-950">
                                            Format: {summary.format}
                                        </span>
                                        <span className="text-xs text-neutral-500">
                                            {summary.file_count} berkas &middot; {summary.entries.length} entri
                                        </span>
                                    </div>

                                    <div className="max-h-72 flex-1 overflow-x-auto overflow-y-auto rounded-xl border border-neutral-200 lg:max-h-[300px]">
                                        <table className="w-full text-left text-xs">
                                            <thead className="sticky top-0 z-10 border-b border-neutral-200 bg-[#FAFAF8] text-neutral-500">
                                                <tr>
                                                    <th className="px-4 py-2.5 font-medium">Nama Entri</th>
                                                    <th className="px-4 py-2.5 font-medium">Ukuran</th>
                                                    <th className="px-4 py-2.5 font-medium">Terkompresi</th>
                                                    <th className="px-4 py-2.5 text-right font-medium">Aksi</th>
                                                </tr>
                                            </thead>
                                            <tbody className="divide-y divide-neutral-100">
                                                {summary.entries.map((entry) => (
                                                    <tr key={entry.name} className="hover:bg-[#FAFAF8]">
                                                        <td className="max-w-[160px] truncate px-4 py-2.5 font-medium text-neutral-900 sm:max-w-xs">
                                                            <span>{entry.name}</span>
                                                            {entry.is_encrypted && (
                                                                <span className="ml-2 rounded-full bg-[#EDE9FE] px-2 py-0.5 text-[10px] font-semibold text-neutral-900">
                                                                    Terenkripsi
                                                                </span>
                                                            )}
                                                        </td>
                                                        <td className="px-4 py-2.5 text-neutral-600">
                                                            {formatBytes(entry.size)}
                                                        </td>
                                                        <td className="px-4 py-2.5 text-neutral-600">
                                                            {formatBytes(entry.compressed_size)}
                                                        </td>
                                                        <td className="px-4 py-2.5 text-right">
                                                            {entry.is_dir ? (
                                                                <span className="text-neutral-400">Direktori</span>
                                                            ) : (
                                                                <button
                                                                    type="button"
                                                                    disabled={extractingName === entry.name}
                                                                    onClick={() => handleExtract(entry.name)}
                                                                    className="rounded-full bg-neutral-950 px-3 py-1 text-[11px] font-medium text-white hover:bg-neutral-800 disabled:opacity-40"
                                                                >
                                                                    {extractingName === entry.name
                                                                        ? 'Mengekstrak...'
                                                                        : 'Ekstrak'}
                                                                </button>
                                                            )}
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            )}
                        </section>
                    )}
                </div>

                <aside className="flex min-w-0 flex-col justify-between gap-5 lg:col-span-4 2xl:col-span-3">
                    <div className="rounded-2xl border border-neutral-200 bg-white p-5">
                        <h3 className="text-center text-sm font-semibold text-neutral-950">Ringkasan Ukuran</h3>

                        <div className="relative mx-auto mt-4 flex h-28 w-48 max-w-full items-end justify-center sm:h-32 sm:w-56">
                            <svg viewBox="0 0 200 110" className="h-full w-full">
                                <path
                                    d="M 20 95 A 80 80 0 0 1 180 95"
                                    fill="none"
                                    stroke="#E5E5E0"
                                    strokeWidth="18"
                                    strokeLinecap="round"
                                />
                                <path
                                    d="M 20 95 A 80 80 0 0 1 180 95"
                                    fill="none"
                                    stroke="#111111"
                                    strokeWidth="18"
                                    strokeLinecap="round"
                                    strokeDasharray={`${(Math.min(100, gaugeRatio) / 100) * 251.2} 251.2`}
                                />
                            </svg>
                            <div className="absolute bottom-2 text-center">
                                <div className="text-xl font-bold text-neutral-950">
                                    {tab === 'compress'
                                        ? compressResult
                                            ? formatBytes(compressResult.archiveSize)
                                            : formatBytes(totalSelectedBytes)
                                        : summary
                                          ? formatBytes(summary.archive_size)
                                          : zipFile
                                            ? formatBytes(zipFile.size)
                                            : '0 B'}
                                </div>
                                <div className="text-[11px] text-neutral-500">
                                    {compressResult || summary
                                        ? `Hemat ${savedPercent}%`
                                        : `Batas ${maxUploadLabel}`}
                                </div>
                            </div>
                        </div>

                        <div className="mt-4 space-y-2 border-t border-neutral-100 pt-3.5">
                            <div className="text-[11px] font-semibold text-neutral-700">Mode Batas Ukuran</div>
                            <div className="space-y-1.5">
                                {LIMIT_MODES.map((mode) => {
                                    const selected = limitMode === mode.key;
                                    const isOpen = openRuleMode === mode.key;
                                    return (
                                        <div key={mode.key} className="relative">
                                            <div
                                                className={`flex items-center justify-between rounded-xl border px-3 py-2 text-xs transition ${
                                                    selected
                                                        ? 'border-neutral-900 bg-[#E0F2FE]/60'
                                                        : 'border-neutral-200 bg-[#FAFAF8] hover:border-neutral-400'
                                                }`}
                                            >
                                                <label className="flex flex-1 cursor-pointer items-center gap-2">
                                                    <input
                                                        type="radio"
                                                        name="limit_mode"
                                                        value={mode.key}
                                                        checked={selected}
                                                        onChange={() => {
                                                            setLimitMode(mode.key);
                                                            setCompressError(null);
                                                            setInspectError(null);
                                                        }}
                                                        className="accent-neutral-950"
                                                    />
                                                    <span className="font-semibold text-neutral-950">{mode.label}</span>
                                                    <span className="text-[11px] text-neutral-600">
                                                        ({mode.sizeLabel})
                                                    </span>
                                                </label>
                                                <button
                                                    type="button"
                                                    aria-label={`Aturan mode ${mode.label}`}
                                                    onClick={() => setOpenRuleMode(isOpen ? null : mode.key)}
                                                    className={`ml-2 inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full border text-[11px] font-bold transition ${
                                                        isOpen
                                                            ? 'border-neutral-950 bg-neutral-950 text-white'
                                                            : 'border-neutral-400 bg-white text-neutral-700 hover:border-neutral-950 hover:text-neutral-950'
                                                    }`}
                                                >
                                                    i
                                                </button>
                                            </div>
                                            {isOpen && (
                                                <div className="mt-1.5 rounded-xl border border-neutral-900 bg-white p-3 text-[11px] leading-relaxed text-neutral-700 shadow-lg">
                                                    <div className="mb-1 flex items-center justify-between font-semibold text-neutral-950">
                                                        <span>
                                                            Aturan {mode.label} ({mode.sizeLabel})
                                                        </span>
                                                        <button
                                                            type="button"
                                                            onClick={() => setOpenRuleMode(null)}
                                                            className="text-neutral-400 hover:text-neutral-950"
                                                        >
                                                            &times;
                                                        </button>
                                                    </div>
                                                    <p>{mode.rule}</p>
                                                </div>
                                            )}
                                        </div>
                                    );
                                })}
                            </div>
                        </div>

                        <div className="mt-5 space-y-3 border-t border-neutral-100 pt-4">
                            <div className="flex items-center justify-between">
                                <span className="text-xs font-semibold text-neutral-950">Detail &amp; Pengaturan</span>
                                <span className="text-[11px] text-neutral-500">
                                    {tab === 'compress' ? outputFormat.toUpperCase() : summary?.format ?? 'Auto'}
                                </span>
                            </div>

                            {tab === 'compress' ? (
                                <>
                                    <div>
                                        <label
                                            htmlFor="output-name"
                                            className="block text-[11px] font-medium text-neutral-600"
                                        >
                                            Nama File Keluaran (opsional)
                                        </label>
                                        <div className="mt-1 flex items-center overflow-hidden rounded-xl border border-neutral-300 bg-[#FAFAF8] focus-within:border-neutral-950">
                                            <input
                                                id="output-name"
                                                type="text"
                                                value={outputName}
                                                onChange={(e) => setOutputName(e.target.value)}
                                                placeholder="rolsrar"
                                                className="w-full bg-transparent px-3 py-2 text-xs text-neutral-900 placeholder:text-neutral-400 focus:outline-none"
                                            />
                                            <span className="border-l border-neutral-200 bg-neutral-100 px-2.5 py-2 text-[11px] font-medium text-neutral-600">
                                                .{outputFormat}
                                            </span>
                                        </div>
                                    </div>

                                    <div>
                                        <label
                                            htmlFor="output-format"
                                            className="block text-[11px] font-medium text-neutral-600"
                                        >
                                            Semua Format Keluaran
                                        </label>
                                        <select
                                            id="output-format"
                                            value={outputFormat}
                                            onChange={(e) => setOutputFormat(e.target.value)}
                                            className="mt-1 block w-full rounded-xl border border-neutral-300 bg-[#FAFAF8] px-3 py-2 text-xs text-neutral-900 focus:border-neutral-950 focus:outline-none"
                                        >
                                            {FORMAT_OPTIONS.map((option) => (
                                                <option key={option.value} value={option.value}>
                                                    {option.label}
                                                </option>
                                            ))}
                                        </select>
                                    </div>

                                    <div>
                                        <div className="flex items-center justify-between text-[11px]">
                                            <label
                                                htmlFor="compression-level"
                                                className="font-medium text-neutral-600"
                                            >
                                                Tingkat Kompresi
                                            </label>
                                            <span className="font-semibold text-neutral-950">
                                                {describeLevel(compressionLevel)}
                                            </span>
                                        </div>
                                        <input
                                            id="compression-level"
                                            type="range"
                                            min={0}
                                            max={9}
                                            step={1}
                                            value={compressionLevel}
                                            onChange={(e) => setCompressionLevel(Number(e.target.value))}
                                            className="mt-2 w-full accent-neutral-950"
                                        />
                                    </div>

                                    <div>
                                        <label
                                            htmlFor="compress-password"
                                            className="block text-[11px] font-medium text-neutral-600"
                                        >
                                            Kata Sandi (khusus ZIP)
                                        </label>
                                        <input
                                            id="compress-password"
                                            type="password"
                                            disabled={outputFormat !== 'zip'}
                                            value={compressPassword}
                                            onChange={(e) => setCompressPassword(e.target.value)}
                                            placeholder={
                                                outputFormat === 'zip' ? 'Opsional' : 'Hanya untuk ZIP'
                                            }
                                            className="mt-1 block w-full rounded-xl border border-neutral-300 bg-[#FAFAF8] px-3 py-2 text-xs text-neutral-900 placeholder:text-neutral-400 focus:border-neutral-950 focus:outline-none disabled:opacity-50"
                                        />
                                    </div>

                                    {compressResult && (
                                        <div className="space-y-2 rounded-xl bg-[#D9F9E6] p-3 text-xs">
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Ukuran Awal</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {formatBytes(compressResult.originalSize)}
                                                </span>
                                            </div>
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Ukuran Arsip</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {formatBytes(compressResult.archiveSize)}
                                                </span>
                                            </div>
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Rasio</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {compressResult.ratioPercent}%
                                                </span>
                                            </div>
                                        </div>
                                    )}
                                </>
                            ) : (
                                <>
                                    <div>
                                        <label
                                            htmlFor="extract-password"
                                            className="block text-[11px] font-medium text-neutral-600"
                                        >
                                            Kata Sandi Arsip Terenkripsi
                                        </label>
                                        <input
                                            id="extract-password"
                                            type="password"
                                            value={extractPassword}
                                            onChange={(e) => setExtractPassword(e.target.value)}
                                            placeholder="Opsional jika terenkripsi"
                                            className="mt-1 block w-full rounded-xl border border-neutral-300 bg-[#FAFAF8] px-3 py-2 text-xs text-neutral-900 placeholder:text-neutral-400 focus:border-neutral-950 focus:outline-none"
                                        />
                                    </div>

                                    {summary && (
                                        <div className="space-y-2 rounded-xl bg-[#E0F2FE] p-3 text-xs">
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Ukuran Awal</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {formatBytes(summary.total_uncompressed_size)}
                                                </span>
                                            </div>
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Ukuran Arsip</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {formatBytes(summary.archive_size)}
                                                </span>
                                            </div>
                                            <div className="flex justify-between">
                                                <span className="text-neutral-700">Rasio</span>
                                                <span className="font-semibold text-neutral-950">
                                                    {summary.ratio_percent}%
                                                </span>
                                            </div>
                                        </div>
                                    )}
                                </>
                            )}
                        </div>
                    </div>

                    <div className="rounded-2xl border border-neutral-900 bg-[#EDE9FE] p-5 text-center">
                        <p className="text-xs font-semibold text-neutral-950">
                            {tab === 'compress'
                                ? 'Siap mengompresi berkas Anda?'
                                : 'Periksa isi arsip dengan aman'}
                        </p>
                        <p className="mt-1 text-[11px] text-neutral-700">
                            Diproses di thread terpisah dengan perlindungan zip slip &amp; zip bomb.
                        </p>
                        <button
                            type="button"
                            disabled={
                                tab === 'compress'
                                    ? compressing || selectedFiles.length === 0
                                    : inspecting || !zipFile
                            }
                            onClick={() => (tab === 'compress' ? handleCompress() : handleInspect())}
                            className="mt-4 inline-flex w-full items-center justify-center gap-2 rounded-full bg-neutral-950 px-5 py-2.5 text-xs font-semibold text-white transition hover:bg-neutral-800 disabled:cursor-not-allowed disabled:opacity-40"
                        >
                            <span>
                                {tab === 'compress'
                                    ? compressing
                                        ? 'Sedang Mengompresi...'
                                        : 'Kompres & Unduh Arsip'
                                    : inspecting
                                      ? 'Membaca Arsip...'
                                      : 'Lihat Isi Arsip'}
                            </span>
                            <span aria-hidden>&rarr;</span>
                        </button>
                    </div>
                </aside>
            </main>
        </div>
    );
}
