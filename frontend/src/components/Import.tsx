import { useState, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Upload, ExternalLink, Loader2, CheckCircle, AlertCircle, FileArchive, X, Link, Layers, GalleryVerticalEnd, Search } from 'lucide-react';
import { Segmented } from './quizlet/ui';
import { importDeck, maker, quizlet, studygo, type QuizletSearchResult } from '../api';
import { hasServer, useAppStatus } from '../native';

function AnkiUrlImport() {
  const { t } = useTranslation();
  const [url, setUrl] = useState('');
  const [importing, setImporting] = useState(false);
  const [result, setResult] = useState<{ success: boolean; message: string } | null>(null);
  const [error, setError] = useState('');

  const handleImport = async () => {
    if (!url.trim()) return;
    setImporting(true);
    setError('');
    setResult(null);
    try {
      const data = await importDeck.fromAnkiWeb(url.trim());
      setResult({ success: true, message: data.message });
      setUrl('');
    } catch (e) {
      setError(e instanceof Error ? e.message : t('import.failed'));
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="card space-y-4">
      <div className="flex items-center gap-3">
        <div className="w-9 h-9 rounded-lg flex items-center justify-center bg-(--accent)/15">
          <Link className="w-4 h-4 text-(--accent)" />
        </div>
        <div>
          <h3 className="font-semibold">{t('import.fromAnkiWeb')}</h3>
          <p className="text-sm text-(--text-secondary)">{t('import.fromAnkiWebHint')}</p>
        </div>
      </div>

      <div className="flex gap-2">
        <input
          className="input flex-1 min-w-0"
          placeholder="https://ankiweb.net/shared/info/123456789"
          value={url}
          onChange={e => setUrl(e.target.value)}
          onKeyDown={e => e.key === 'Enter' && !importing && handleImport()}
          disabled={importing}
        />
        <button
          className="btn btn-primary flex items-center gap-2 shrink-0"
          onClick={handleImport}
          disabled={importing || !url.trim()}
        >
          {importing ? <Loader2 className="w-4 h-4 animate-spin" /> : <CheckCircle className="w-4 h-4" />}
          {importing ? t('import.importingDots') : t('import.importBtn')}
        </button>
      </div>

      {importing && (
        <p className="text-sm text-(--text-secondary) flex items-center gap-2">
          <Loader2 className="w-3 h-3 animate-spin" />
          {t('import.openingDeck')}
        </p>
      )}

      {error && (
        <div className="flex items-center gap-2 text-sm text-(--error)">
          <AlertCircle className="w-4 h-4 shrink-0" />
          {error}
        </div>
      )}

      {result && (
        <div className={`flex items-center gap-2 text-sm p-3 rounded-lg ${result.success ? 'bg-green-400/10 text-green-400' : 'bg-red-400/10 text-red-400'}`}>
          {result.success ? <CheckCircle className="w-4 h-4 shrink-0" /> : <AlertCircle className="w-4 h-4 shrink-0" />}
          {result.message}
        </div>
      )}
    </div>
  );
}

interface ImportState {
  fileName: string;
  fileSize: number;
  startedAt: number;
  stage: 'uploading' | 'processing' | 'finalizing';
  progress: number;
}

type QuizletCard = { front: string; back: string; image?: string | null };

function QuizletImport() {
  const { t } = useTranslation();
  const [url, setUrl] = useState('');
  const [scraping, setScraping] = useState(false);
  const [preview, setPreview] = useState<{ title: string; cards: QuizletCard[] } | null>(null);
  const [deckName, setDeckName] = useState('');
  const [importing, setImporting] = useState(false);
  const [imgDownload, setImgDownload] = useState<{ done: number; total: number } | null>(null);
  const [result, setResult] = useState<{ success: boolean; message: string } | null>(null);
  const [error, setError] = useState('');

  const [query, setQuery] = useState('');
  const [source, setSource] = useState<'quizlet' | 'studygo'>('quizlet');
  const [searching, setSearching] = useState(false);
  // One list for both sources; StudyGo drills down book → chapter → list, `open` says what a click does.
  const [results, setResults] = useState<{ key: string; title: string; detail?: string; open: () => void }[] | null>(null);

  const browse = async (load: () => Promise<typeof results>) => {
    setSearching(true);
    setError('');
    try {
      setResults(await load());
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSearching(false);
    }
  };

  const openStudyGoChapter = (id: number) => browse(async () => (await studygo.chapter(id)).lists.map(l => ({
    key: `l${l.id}`, title: l.title, detail: l.words ?? undefined,
    open: () => handleScrape(`https://studygo.com/nl/learn/lists/${l.id}/`),
  })));
  const openStudyGoBook = (id: number) => browse(async () => (await studygo.book(id)).chapters.map(c => ({
    key: `c${c.id}`, title: c.title, open: () => openStudyGoChapter(c.id),
  })));

  const handleSearch = async () => {
    if (!query.trim()) return;
    if (source === 'studygo') {
      return browse(async () => (await studygo.search(query.trim())).results.map(b => ({
        key: `b${b.id}`, title: [b.title, b.subject].filter(Boolean).join(' · '), detail: b.grades, open: () => openStudyGoBook(b.id),
      })));
    }
    setSearching(true);
    setError('');
    try {
      setResults((await quizlet.search(query.trim())).results.map((r: QuizletSearchResult) => ({
        key: r.id, title: r.title, detail: r.terms != null ? t('import.termCount', { count: r.terms }) : undefined,
        open: () => handleScrape(r.url),
      })));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSearching(false);
    }
  };

  const handleScrape = async (picked?: string) => {
    if (picked) { setUrl(picked); setResults(null); }
    const link = (picked ?? url).trim();
    if (!link) return;
    setScraping(true);
    setError('');
    setPreview(null);
    setResult(null);
    try {
      const data = /studygo\.com|wrts\.nl/.test(link) ? await studygo.scrape(link) : await quizlet.scrape(link);
      setPreview(data);
      setDeckName(data.title);
    } catch (e) {
      setError(e instanceof Error ? e.message : t('import.scrapeFailed'));
    } finally {
      setScraping(false);
    }
  };

  const handleSave = async () => {
    if (!preview || !deckName.trim()) return;
    setImporting(true);
    setResult(null);

    const imageIndices = preview.cards
      .map((c, i) => (c.image && !c.image.startsWith('data:') ? i : -1))
      .filter(i => i >= 0);

    const cards = preview.cards.map(c => ({ ...c }));

    if (imageIndices.length > 0) {
      setImgDownload({ done: 0, total: imageIndices.length });
      let done = 0;
      for (const idx of imageIndices) {
        try {
          const res = await quizlet.fetchImage(cards[idx].image!);
          cards[idx].image = res.data;
        } catch {
          // keep original URL if download fails
        }
        done++;
        setImgDownload({ done, total: imageIndices.length });
      }
      setImgDownload(null);
    }

    try {
      // Imports become a real Anki deck (Basic notes), so they sync to every device.
      await maker.saveSimple(deckName.trim(), cards.map(c => ({
        term: c.front, definition: c.back,
        definition_image: c.image?.startsWith('data:') ? c.image : null,
      })), [], false);
      setResult({ success: true, message: t('import.savedAs', { name: deckName, count: cards.length }) });
      setPreview(null);
      setUrl('');
    } catch (e) {
      setResult({ success: false, message: e instanceof Error ? e.message : t('import.failed') });
    } finally {
      setImporting(false);
    }
  };

  return (
    <div className="card space-y-4">
      <div className="flex items-center gap-3">
        <div className="w-9 h-9 rounded-lg flex items-center justify-center" style={{ background: '#4257b2' }}>
          <span className="text-white font-bold text-sm">Q</span>
        </div>
        <div>
          <h3 className="font-semibold">{t('import.fromQuizlet')}</h3>
          <p className="text-sm text-(--text-secondary)">{t('import.fromQuizletHint')}</p>
        </div>
      </div>

      <div className="space-y-2">
        <div className="flex gap-2">
          <select className="input w-auto shrink-0" value={source} onChange={e => { setSource(e.target.value as 'quizlet' | 'studygo'); setResults(null); }}>
            <option value="quizlet">Quizlet</option>
            <option value="studygo">StudyGo</option>
          </select>
          <input className="input flex-1 min-w-0" placeholder={t(source === 'studygo' ? 'import.searchStudyGo' : 'import.searchQuizlet')} value={query}
            onChange={e => setQuery(e.target.value)} onKeyDown={e => e.key === 'Enter' && !searching && handleSearch()} />
          <button className="btn btn-secondary flex items-center gap-2 shrink-0" onClick={handleSearch} disabled={searching || !query.trim()}>
            {searching ? <Loader2 className="w-4 h-4 animate-spin" /> : <Search className="w-4 h-4" />} {t('import.search')}
          </button>
        </div>
        {results && (results.length === 0
          ? <p className="text-sm text-(--text-secondary)">{t('import.noResults')}</p>
          : <div className="max-h-72 overflow-y-auto rounded-lg border border-white/8 divide-y divide-white/5">
              {results.map(r => (
                <button key={r.key} onClick={r.open} disabled={scraping || searching}
                  className="w-full flex items-center justify-between gap-3 px-3 py-2 text-left text-sm hover:bg-(--bg-tertiary) transition-colors">
                  <span className="truncate">{r.title}</span>
                  {r.detail && <span className="shrink-0 text-xs text-(--text-secondary)">{r.detail}</span>}
                </button>
              ))}
            </div>)}
      </div>

      <div className="flex gap-2">
        <input
          className="input flex-1 min-w-0"
          placeholder="https://quizlet.com/123456/… or https://studygo.com/nl/learn/lists/…"
          value={url}
          onChange={e => setUrl(e.target.value)}
          onKeyDown={e => e.key === 'Enter' && !scraping && handleScrape()}
          disabled={scraping}
        />
        <button
          className="btn btn-primary flex items-center gap-2 shrink-0"
          onClick={() => handleScrape()}
          disabled={scraping || !url.trim()}
        >
          {scraping ? <Loader2 className="w-4 h-4 animate-spin" /> : <Link className="w-4 h-4" />}
          {scraping ? t('import.fetching') : t('import.preview')}
        </button>
      </div>

      {scraping && (
        <p className="text-sm text-(--text-secondary) flex items-center gap-2">
          <Loader2 className="w-3 h-3 animate-spin" />
          {t('import.loadingDeck')}
        </p>
      )}

      {error && (
        <div className="flex items-center gap-2 text-sm text-(--error)">
          <AlertCircle className="w-4 h-4 shrink-0" />
          {error}
        </div>
      )}

      {preview && (
        <div className="space-y-3">
          <span className="text-sm text-(--text-secondary)">{t('import.cardsFound', { count: preview.cards.length })}</span>

          <div>
            <label className="block text-sm text-(--text-secondary) mb-1">{t('import.deckName')}</label>
            <input
              className="input w-full"
              value={deckName}
              onChange={e => setDeckName(e.target.value)}
            />
          </div>

          {(() => {
            const hasImages = preview.cards.some(c => c.image);
            return <div className="rounded-lg border border-(--bg-tertiary) overflow-hidden">
            <div className="max-h-72 overflow-y-auto">
              <table className="w-full text-sm">
                <thead className="sticky top-0 z-10">
                  <tr className="bg-(--bg-tertiary) text-(--text-secondary)">
                    {hasImages && <th className="px-3 py-2 text-left w-10">{t('import.img')}</th>}
                    <th className="px-3 py-2 text-left">{t('import.front')}</th>
                    <th className="px-3 py-2 text-left">{t('import.back')}</th>
                  </tr>
                </thead>
                <tbody>
                  {preview.cards.map((card, i) => (
                    <tr key={i} className="border-t border-(--bg-tertiary)">
                      {hasImages && (
                        <td className="px-3 py-2">
                          {card.image ? (
                            <img src={card.image} alt="" className="w-8 h-8 object-cover rounded" />
                          ) : (
                            <span className="w-8 h-8 block" />
                          )}
                        </td>
                      )}
                      <td className="px-3 py-2">{card.front}</td>
                      <td className="px-3 py-2 text-(--text-secondary)">{card.back}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>;
          })()}

          {/* Image download progress bar */}
          {imgDownload && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs text-(--text-secondary)">
                <span className="flex items-center gap-1.5">
                  <Loader2 className="w-3 h-3 animate-spin" />
                  {t('import.downloadingImages')}
                </span>
                <span>{imgDownload.done} / {imgDownload.total}</span>
              </div>
              <div className="w-full bg-(--bg-tertiary) rounded-full h-1.5 overflow-hidden">
                <div
                  className="h-full bg-(--accent) transition-all duration-300"
                  style={{ width: `${(imgDownload.done / imgDownload.total) * 100}%` }}
                />
              </div>
            </div>
          )}

          <button
            className="btn btn-primary w-full flex items-center justify-center gap-2"
            onClick={handleSave}
            disabled={importing || !deckName.trim()}
          >
            {importing ? <Loader2 className="w-4 h-4 animate-spin" /> : <CheckCircle className="w-4 h-4" />}
            {imgDownload
              ? t('import.downloadingImagesN', { done: imgDownload.done, total: imgDownload.total })
              : importing
              ? t('import.saving')
              : t('import.saveToQuizlet', { count: preview.cards.length })}
          </button>
        </div>
      )}

      {result && (
        <div className={`flex items-center gap-2 text-sm p-3 rounded-lg ${result.success ? 'bg-green-400/10 text-green-400' : 'bg-red-400/10 text-red-400'}`}>
          {result.success ? <CheckCircle className="w-4 h-4 shrink-0" /> : <AlertCircle className="w-4 h-4 shrink-0" />}
          {result.message}
        </div>
      )}
    </div>
  );
}

function AnkiImport() {
  const { t } = useTranslation();
  const [file, setFile] = useState<File | null>(null);
  const [uploading, setUploading] = useState(false);
  const [uploadProgress, setUploadProgress] = useState(0);
  const [importStage, setImportStage] = useState<'uploading' | 'processing' | 'finalizing' | null>(null);
  const [result, setResult] = useState<{ success: boolean; message: string } | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [restoredImport, setRestoredImport] = useState<ImportState | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  // Restore import state from localStorage on mount
  useEffect(() => {
    const savedImport = localStorage.getItem('ankibase-import-state');
    if (savedImport) {
      try {
        const state: ImportState = JSON.parse(savedImport);
        // Only restore if import started within last 30 minutes
        const age = Date.now() - state.startedAt;
        if (age < 30 * 60 * 1000) {
          setRestoredImport(state);
        } else {
          // Clear old import state
          localStorage.removeItem('ankibase-import-state');
        }
      } catch (err) {
        console.error('Failed to restore import state:', err);
        localStorage.removeItem('ankibase-import-state');
      }
    }
  }, []);

  // Save import state to localStorage when it changes
  useEffect(() => {
    if (uploading && file) {
      const state: ImportState = {
        fileName: file.name,
        fileSize: file.size,
        startedAt: Date.now(),
        stage: importStage || 'uploading',
        progress: uploadProgress,
      };
      localStorage.setItem('ankibase-import-state', JSON.stringify(state));
    }
  }, [uploading, file, importStage, uploadProgress]);

  const clearImportState = () => {
    localStorage.removeItem('ankibase-import-state');
    setRestoredImport(null);
  };

  const handleFileSelect = (selectedFile: File | null) => {
    if (selectedFile && selectedFile.name.endsWith('.apkg')) {
      setFile(selectedFile);
      setResult(null);
    } else if (selectedFile) {
      setResult({ success: false, message: t('import.onlyApkg', 'Only .apkg files are supported') });
    }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setDragOver(false);
    const droppedFile = e.dataTransfer.files[0];
    handleFileSelect(droppedFile);
  };

  const handleUpload = async () => {
    if (!file) return;

    setUploading(true);
    setResult(null);
    setUploadProgress(0);
    setImportStage('uploading');

    try {
      const res = await importDeck.upload(file, (progress) => {
        setUploadProgress(progress);
        if (progress === 100) {
          // Once upload completes, show processing stage
          setImportStage('processing');
        }
      });

      // Show finalizing stage briefly
      setImportStage('finalizing');
      await new Promise(resolve => setTimeout(resolve, 500));

      setResult(res);
      setFile(null);
      if (fileInputRef.current) {
        fileInputRef.current.value = '';
      }
      // Clear localStorage on success
      localStorage.removeItem('ankibase-import-state');
    } catch (err) {
      setResult({
        success: false,
        message: err instanceof Error ? err.message : t('import.failed'),
      });
      // Clear localStorage on error
      localStorage.removeItem('ankibase-import-state');
    } finally {
      setUploading(false);
      setImportStage(null);
      setUploadProgress(0);
    }
  };

  return (
    <div className="space-y-4">
      {/* Restored import notice */}
      {restoredImport && !uploading && (
        <div className="card border-2 border-yellow-500/30 bg-yellow-500/10">
          <div className="flex items-start justify-between gap-3 mb-3">
            <div className="flex items-center gap-2">
              <Loader2 className="w-5 h-5 animate-spin text-yellow-400" />
              <h3 className="font-semibold text-yellow-400">{t('import.inProgress', 'Import in Progress')}</h3>
            </div>
            <button onClick={clearImportState} className="icon-btn">
              <X className="w-4 h-4" />
            </button>
          </div>
          <div className="space-y-2 text-sm">
            <p><span className="font-medium">{t('import.file', 'File')}:</span> {restoredImport.fileName} ({(restoredImport.fileSize / 1024 / 1024).toFixed(2)} MB)</p>
            <p><span className="font-medium">{t('import.started', 'Started')}:</span> {new Date(restoredImport.startedAt).toLocaleTimeString()}</p>
            <p className="text-(--text-secondary) mt-3">
              {t('import.backgroundMessage', 'An import was in progress when you left this page. It may still be processing in the background. Check your Decks tab to see if the import has completed.')}
            </p>
          </div>
        </div>
      )}

      {/* Browse AnkiWeb link */}
      <div className="card">
        <h3 className="font-semibold mb-3">{t('import.browseDecks', 'Browse Shared Decks')}</h3>
        <p className="text-(--text-secondary) text-sm mb-4">
          {t('import.browseDescription', 'Find and download shared decks from AnkiWeb, then import them here.')}
        </p>
        <a
          href="https://ankiweb.net/shared/decks"
          target="_blank"
          rel="noopener noreferrer"
          className="btn btn-secondary inline-flex items-center gap-2"
        >
          <ExternalLink className="w-4 h-4" />
          {t('import.browseAnkiWeb', 'Browse AnkiWeb Shared Decks')}
        </a>
      </div>

      {/* Upload area */}
      <div className="card">
        <h3 className="font-semibold mb-3">{t('import.uploadFile', 'Upload Deck File')}</h3>

        <div
          onDragOver={(e) => {
            e.preventDefault();
            setDragOver(true);
          }}
          onDragLeave={() => setDragOver(false)}
          onDrop={handleDrop}
          onClick={() => !uploading && fileInputRef.current?.click()}
          className={`border-2 border-dashed rounded-lg p-8 text-center transition-colors ${
            uploading
              ? 'cursor-not-allowed opacity-50'
              : dragOver
              ? 'border-(--accent) bg-(--accent)/10 cursor-pointer'
              : 'border-(--bg-tertiary) hover-border-secondary cursor-pointer'
          }`}
        >
          <input
            ref={fileInputRef}
            type="file"
            accept=".apkg"
            onChange={(e) => handleFileSelect(e.target.files?.[0] || null)}
            className="hidden"
            disabled={uploading}
          />

          {file ? (
            <div className="flex flex-col items-center gap-2">
              <FileArchive className="w-12 h-12 text-(--accent)" />
              <p className="font-medium">{file.name}</p>
              <p className="text-sm text-(--text-secondary)">
                {(file.size / 1024 / 1024).toFixed(2)} MB
              </p>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-2">
              <Upload className="w-12 h-12 text-(--text-secondary)" />
              <p className="text-(--text-secondary)">
                {uploading ? t('import.importing') : t('import.dragDrop')}
              </p>
            </div>
          )}
        </div>

        {/* Upload button */}
        {file && !uploading && (
          <button
            onClick={handleUpload}
            className="btn btn-primary w-full mt-4 flex items-center justify-center gap-2"
          >
            <Upload className="w-5 h-5" />
            {t('import.importDeck')}
          </button>
        )}

        {/* Progress bar during upload */}
        {uploading && (
          <div className="mt-4 space-y-3">
            <div className="flex items-center justify-between text-sm">
              <span className="flex items-center gap-2">
                <Loader2 className="w-4 h-4 animate-spin" />
                {importStage === 'uploading' && t('import.uploading', 'Uploading...')}
                {importStage === 'processing' && t('import.processing', 'Processing import...')}
                {importStage === 'finalizing' && t('import.finalizing', 'Finalizing...')}
              </span>
              {importStage === 'uploading' && (
                <span className="text-(--text-secondary)">{uploadProgress}%</span>
              )}
            </div>

            {/* Progress bar */}
            <div className="w-full bg-(--bg-tertiary) rounded-full h-2 overflow-hidden">
              <div
                className="h-full bg-(--accent) transition-all duration-300"
                style={{
                  width: importStage === 'uploading'
                    ? `${uploadProgress}%`
                    : importStage === 'processing'
                    ? '100%'
                    : '100%'
                }}
              >
                {importStage !== 'uploading' && (
                  <div className="h-full w-full bg-gradient-to-r from-transparent via-white/20 to-transparent animate-shimmer" />
                )}
              </div>
            </div>

            {importStage === 'processing' && (
              <p className="text-xs text-(--text-secondary)">
                {t('import.processingMessage', 'This may take a few minutes for large decks. You can safely refresh or switch tabs - the import will continue in the background.')}
              </p>
            )}
          </div>
        )}

        {/* Result message */}
        {result && (
          <div
            className={`mt-4 p-4 rounded-lg flex items-center gap-3 ${
              result.success ? 'bg-green-400/10 text-green-400' : 'bg-red-400/10 text-red-400'
            }`}
          >
            {result.success ? (
              <CheckCircle className="w-5 h-5 shrink-0" />
            ) : (
              <AlertCircle className="w-5 h-5 shrink-0" />
            )}
            <span>{result.message}</span>
          </div>
        )}
      </div>

      {/* Instructions */}
      <div className="card">
        <h3 className="font-semibold mb-3">{t('import.howToImport', 'How to Import')}</h3>
        <ol className="list-decimal list-inside space-y-2 text-(--text-secondary) text-sm">
          <li>{t('import.step1', 'Visit AnkiWeb Shared Decks using the link above')}</li>
          <li>{t('import.step2', 'Search for a deck you want to study')}</li>
          <li>{t('import.step3', 'Click "Download" on the deck page to get the .apkg file')}</li>
          <li>{t('import.step4', 'Drag the downloaded file here or click to upload')}</li>
          <li>{t('import.step5', 'The deck will be imported and appear in your Decks tab')}</li>
        </ol>
      </div>

      <style>{`
        @keyframes shimmer {
          0% { transform: translateX(-100%); }
          100% { transform: translateX(100%); }
        }
        .animate-shimmer {
          animation: shimmer 1.5s infinite;
        }
      `}</style>
    </div>
  );
}

function QuizletBrowse() {
  const { t } = useTranslation();
  return (
    <>
      <div className="card">
        <h3 className="font-semibold mb-3">{t('import.browseQuizlet')}</h3>
        <p className="text-(--text-secondary) text-sm mb-4">
          {t('import.browseQuizletHint')}
        </p>
        <a
          href="https://quizlet.com/search"
          target="_blank"
          rel="noopener noreferrer"
          className="btn btn-secondary inline-flex items-center gap-2"
        >
          <ExternalLink className="w-4 h-4" />
          {t('import.searchQuizlet')}
        </a>
      </div>

      <div className="card">
        <h3 className="font-semibold mb-3">{t('import.howTo')}</h3>
        <ol className="list-decimal list-inside space-y-2 text-(--text-secondary) text-sm">
          <li>{t('import.qStep1')}</li>
          <li>{t('import.qStep2')}</li>
          <li>{t('import.qStep3')}</li>
          <li>{t('import.qStep4')}</li>
        </ol>
      </div>
    </>
  );
}

export function Import() {
  const [tab, setTab] = useState<'anki' | 'quizlet'>('anki');
  // Links (AnkiWeb, Quizlet) are fetched by the AnkiBase server; files import on the phone.
  const server = hasServer(useAppStatus());

  return (
    <div className="space-y-5">
      {/* Big two-way switch: where are you importing from? */}
      {server && (
        <Segmented size="lg" full value={tab} onChange={setTab} options={[
          { value: 'anki', label: 'Anki', icon: <Layers className="w-[18px] h-[18px] shrink-0" /> },
          { value: 'quizlet', label: 'Quizlet', icon: <GalleryVerticalEnd className="w-[18px] h-[18px] shrink-0" /> },
        ]} />
      )}

      {(tab === 'anki' || !server) && (
        <div className="space-y-4">
          {server && <AnkiUrlImport />}
          <AnkiImport />
        </div>
      )}
      {tab === 'quizlet' && server && (
        <div className="space-y-4">
          <QuizletImport />
          <QuizletBrowse />
        </div>
      )}
    </div>
  );
}
