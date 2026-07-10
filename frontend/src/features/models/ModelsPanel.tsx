import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

const TrashIcon = () => (
  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M3 6h18" />
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
  </svg>
);

interface CatalogEntry {
  id: string;
  name: string;
  description: string;
  size_label: string;
  filename: string;
  tags: string[];
  installed: boolean;
  download?: {
    status: string;
    progress: number;
    error?: string;
  };
}

interface ApiResponse<T> {
  success: boolean;
  data?: T;
  error?: string;
}

interface ModelsPanelProps {
  isDark: boolean;
  textColor: string;
  mutedColor: string;
  borderColor: string;
  activeModel: string;
  installedModels: string[];
  onModelsChanged: () => void;
  totalMemory?: number;
}

const FALLBACK_CATALOG: CatalogEntry[] = [
  {
    id: "smollm2-360m",
    name: "SmolLM2 360M Instruct",
    description: "Starter sample model. Proves the system works. Fast but limited context. Cannot be deleted.",
    size_label: "~300 MB",
    filename: "SmolLM2-360M-Instruct-Q4_K_M.gguf",
    tags: ["Starter", "Sample", "Fast"],
    installed: false,
  },
  {
    id: "h2o-danube3-500m",
    name: "H2O Danube3 500M Chat",
    description: "Purpose-built chatbot for basic hardware. Very light and fast.",
    size_label: "~320 MB",
    filename: "H2O-Danube3-500M-Chat-Q4_K_M.gguf",
    tags: ["Chat", "Light"],
    installed: false,
  },
  {
    id: "qwen-0.5b-instruct",
    name: "Qwen2.5 0.5B Instruct",
    description: "Ultra-fast. Good for basic chat. Weak on long memory recall.",
    size_label: "~350 MB",
    filename: "Qwen2.5-0.5B-Instruct-Q4_K_M.gguf",
    tags: ["Fast", "Light"],
    installed: false,
  },
  {
    id: "qwen-0.5b-coder",
    name: "Qwen2.5 Coder 0.5B",
    description: "Fast code snippets only. Extremely light coding assistant.",
    size_label: "~469 MB",
    filename: "Qwen2.5-Coder-0.5B-Instruct-Q4_K_M.gguf",
    tags: ["Code", "Fast"],
    installed: false,
  },
  {
    id: "llama-3.2-1b",
    name: "Llama 3.2 1B Instruct",
    description: "Meta edge model. 128k context. Excellent for basic chat and RAG.",
    size_label: "~770 MB",
    filename: "Llama-3.2-1B-Instruct-Q4_K_M.gguf",
    tags: ["Meta", "RAG", "Chat"],
    installed: false,
  },
  {
    id: "qwen-1.5b-coder",
    name: "Qwen2.5 Coder 1.5B Instruct",
    description: "Exceptional coding assistant: programming reasoning, multi-language coding. Top 1.5B pick.",
    size_label: "~1.0 GB",
    filename: "qwen2.5-coder-1.5b-instruct-q4_k_m.gguf",
    tags: ["Recommended", "Chat", "Code"],
    installed: false,
  },
  {
    id: "qwen-1.5b-instruct",
    name: "Qwen2.5 1.5B Instruct",
    description: "Best memory + chat balance. Recommended for PortableAI recall.",
    size_label: "~1.0 GB",
    filename: "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
    tags: ["Recommended", "Memory", "Best"],
    installed: false,
  },
  {
    id: "gemma-2-2b",
    name: "Gemma 2 2B Instruct",
    description: "Feels smarter than size suggests. High quality daily chat model.",
    size_label: "~1.6 GB",
    filename: "gemma-2-2b-it-Q4_K_M.gguf",
    tags: ["Recommended", "Google", "Chat"],
    installed: false,
  },
  {
    id: "qwen-3b-instruct",
    name: "Qwen2.5 3B Instruct",
    description: "Very capable mid-sized model. Good balance of speed and logic.",
    size_label: "~1.9 GB",
    filename: "Qwen2.5-3B-Instruct-Q4_K_M.gguf",
    tags: ["Chat", "Logic"],
    installed: false,
  },
  {
    id: "llama-3.2-3b",
    name: "Llama 3.2 3B Instruct",
    description: "Meta edge model. Amazing conversational capabilities and reasoning.",
    size_label: "~2.0 GB",
    filename: "Llama-3.2-3B-Instruct-Q4_K_M.gguf",
    tags: ["Recommended", "Meta", "Chat"],
    installed: false,
  },
  {
    id: "phi-3.5-mini",
    name: "Phi-3.5 Mini Instruct",
    description: "Microsoft 3.8B. Strong logic and coding. Needs 8 GB+ RAM.",
    size_label: "~2.2 GB",
    filename: "Phi-3.5-mini-instruct-Q4_K_M.gguf",
    tags: ["Code", "Reasoning"],
    installed: false,
  },
  {
    id: "minicpm3-4b",
    name: "MiniCPM3 4B Instruct",
    description: "Outperforms many 7B models. Excellent bilingual capabilities.",
    size_label: "~2.8 GB",
    filename: "minicpm3-4b-q4_k_m.gguf",
    tags: ["Chat", "Bilingual"],
    installed: false,
  },
  {
    id: "llama-3.1-8b",
    name: "Llama 3.1 8B Instruct",
    description: "Meta standard 8B parameter model. Highly robust instruction solver.",
    size_label: "~4.7 GB",
    filename: "Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf",
    tags: ["Meta", "Standard"],
    installed: false,
  },
  {
    id: "gemma-2-9b",
    name: "Gemma 2 9B Instruct",
    description: "Google's best 9B model. Extremely analytical reasoning. High resource requirement.",
    size_label: "~5.4 GB",
    filename: "gemma-2-9b-it-Q4_K_M.gguf",
    tags: ["Google", "Analytical"],
    installed: false,
  },
];

function mergeCatalog(apiItems: CatalogEntry[], installed: string[]): CatalogEntry[] {
  const installedSet = new Set(installed);
  const byId = new Map<string, CatalogEntry>();

  const itemsToUse = apiItems.length > 0 ? apiItems : FALLBACK_CATALOG;

  for (const item of itemsToUse) {
    byId.set(item.id, {
      ...item,
      tags: item.tags ?? [],
      installed: item.installed ?? installedSet.has(item.filename),
    });
  }

  return Array.from(byId.values());
}

function CatalogCard({
  item,
  isDark,
  textColor,
  mutedColor,
  borderColor,
  cardBg,
  onDownload,
  onDelete,
  onCancelDownload,
  totalMemory,
}: {
  item: CatalogEntry;
  isDark: boolean;
  textColor: string;
  mutedColor: string;
  borderColor: string;
  cardBg: string;
  onDownload: (id: string) => void;
  onDelete: (id: string) => void;
  onCancelDownload: (id: string) => void;
  totalMemory?: number;
}) {
  const dl = item.download;
  const isDownloading = dl?.status === 'downloading';
  const progress = dl?.progress ?? 0;
  
  // Calculate if memory is insufficient
  let requiredRam = 0;
  const sizeStr = item.size_label.toLowerCase();
  if (sizeStr.includes('gb')) {
    requiredRam = parseFloat(sizeStr) * 1024 * 1024 * 1024;
  } else if (sizeStr.includes('mb')) {
    requiredRam = parseFloat(sizeStr) * 1024 * 1024;
  }
  requiredRam *= 1.8; // Approximate memory needed (model size + KV cache + context)

  const isMemoryInsufficient = totalMemory ? totalMemory < requiredRam : false;
  
  // Dynamic recommendation based on RAM
  let isRecommended = item.tags.includes('Recommended');
  if (totalMemory && totalMemory < 16 * 1024 * 1024 * 1024 && sizeStr.includes('gb') && parseFloat(sizeStr) > 3) {
    // If < 16GB RAM and model > 3GB, not recommended
    isRecommended = false;
  }


  return (
    <div
      style={{
        padding: '24px',
        borderRadius: '14px',
        border: `1px solid ${isRecommended ? '#FF6B35' : borderColor}`,
        background: cardBg,
        display: 'flex',
        flexDirection: 'column',
        gap: '16px',
        height: '100%',
        boxSizing: 'border-box',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '8px' }}>
        <div>
          <div style={{ color: textColor, fontWeight: 600, fontSize: '16px' }}>{item.name}</div>
          <div style={{ color: mutedColor, fontSize: '13px', marginTop: '4px' }}>{item.size_label}</div>
        </div>
        {isRecommended && (
          <span
            style={{
              fontSize: '10px',
              fontWeight: 600,
              padding: '3px 8px',
              borderRadius: '999px',
              background: '#FFF0EB',
              color: '#FF6B35',
              flexShrink: 0,
            }}
          >
            Recommended
          </span>
        )}
      </div>
      <p style={{ margin: 0, color: mutedColor, fontSize: '13px', lineHeight: 1.5 }}>{item.description}</p>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px' }}>
        {item.tags.filter((t) => t !== 'Recommended').map((tag) => (
          <span
            key={tag}
            style={{
              fontSize: '11px',
              padding: '3px 8px',
              borderRadius: '999px',
              background: isDark ? '#2A2A2A' : '#F0F0F0',
              color: mutedColor,
            }}
          >
            {tag}
          </span>
        ))}
      </div>
      <div style={{ marginTop: 'auto', display: 'flex', flexDirection: 'column' }}>
        {item.installed ? (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <div style={{ color: '#22C55E', fontSize: '13px', fontWeight: 500 }}>Installed</div>
              {isMemoryInsufficient && (
                <span style={{ fontSize: '11px', color: '#EF4444', background: '#EF444420', padding: '2px 6px', borderRadius: '4px' }}>
                  Low RAM
                </span>
              )}
            </div>
            {item.id !== 'smollm2-360m' && (
              <button
                onClick={() => onDelete(item.id)}
                title="Delete this model"
                style={{
                  padding: '6px',
                  borderRadius: '6px',
                  border: 'none',
                  background: '#FF113320',
                  color: '#FF1133',
                  cursor: 'pointer',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center'
                }}
              >
                <TrashIcon />
              </button>
            )}
          </div>
        ) : isDownloading ? (
          <div>
            <div
              style={{
                height: '6px',
                borderRadius: '3px',
                background: isDark ? '#333' : '#EAEAEA',
                overflow: 'hidden',
                marginBottom: '8px',
              }}
            >
              <div
                style={{
                  height: '100%',
                  width: `${Math.min(100, progress)}%`,
                  background: '#FF6B35',
                  transition: 'width 0.3s ease',
                }}
              />
            </div>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <span style={{ color: mutedColor, fontSize: '12px' }}>
                Downloading… {progress.toFixed(0)}%
              </span>
              <button
                onClick={() => onCancelDownload(item.id)}
                title="Cancel download"
                style={{
                  background: 'none',
                  border: 'none',
                  color: '#EF4444',
                  cursor: 'pointer',
                  padding: '2px 6px',
                  borderRadius: '4px',
                  fontSize: '11px',
                  fontWeight: 500,
                  display: 'flex',
                  alignItems: 'center',
                  gap: '4px',
                }}
                onMouseOver={(e) => { e.currentTarget.style.background = '#EF444415'; }}
                onMouseOut={(e) => { e.currentTarget.style.background = 'none'; }}
              >
                Cancel
              </button>
            </div>
          </div>
        ) : dl?.status === 'error' ? (
          <div>
            <div style={{ color: '#EF4444', fontSize: '12px', marginBottom: '8px' }}>{dl.error}</div>
            <button
              onClick={() => onDownload(item.id)}
              style={{
                padding: '8px 14px',
                borderRadius: '8px',
                border: 'none',
                background: '#FF6B35',
                color: '#FFF',
                fontSize: '13px',
                fontWeight: 500,
                cursor: 'pointer',
              }}
            >
              Retry download
            </button>
          </div>
        ) : (
          <button
            onClick={() => onDownload(item.id)}
            disabled={isMemoryInsufficient}
            style={{
              padding: '8px 14px',
              borderRadius: '8px',
              border: 'none',
              background: isMemoryInsufficient ? (isDark ? '#444' : '#CCC') : '#FF6B35',
              color: isMemoryInsufficient ? (isDark ? '#888' : '#888') : '#FFF',
              fontSize: '13px',
              fontWeight: 500,
              cursor: isMemoryInsufficient ? 'not-allowed' : 'pointer',
              alignSelf: 'flex-start',
              opacity: isMemoryInsufficient ? 0.7 : 1,
            }}
            title={isMemoryInsufficient ? 'Insufficient system RAM to run this model' : ''}
          >
            {isMemoryInsufficient ? 'Unsupported (Low RAM)' : 'Download'}
          </button>
        )}
      </div>
    </div>
  );
}

export function ModelsPanel({
  isDark,
  textColor,
  mutedColor,
  borderColor,
  activeModel,
  installedModels,
  onModelsChanged,
  totalMemory,
}: ModelsPanelProps) {
  const [catalog, setCatalog] = useState<CatalogEntry[]>([]);
  const [loading, setLoading] = useState(true);

  // Track which downloads already triggered a rescan to prevent duplicate calls
  const completedIdsRef = useRef<Set<string>>(new Set());
  // Debounce timer for onModelsChanged after completion
  const modelsChangedTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const fetchCatalog = useCallback(async () => {
    try {
      const res = await fetch('/api/models/catalog');
      const json: ApiResponse<CatalogEntry[]> = await res.json();
      if (json.success && json.data) {
        setCatalog(mergeCatalog(json.data, installedModels));
      } else {
        setCatalog(mergeCatalog([], installedModels));
      }
    } catch (e) {
      console.error('Failed to load model catalog', e);
      setCatalog(mergeCatalog([], installedModels));
    } finally {
      setLoading(false);
    }
  }, [installedModels]);

  const [modelToDelete, setModelToDelete] = useState<CatalogEntry | null>(null);

  const confirmDeleteModel = async () => {
    if (!modelToDelete) return;
    try {
      await fetch(`/api/models/delete/${modelToDelete.id}`, { method: 'DELETE' });
      onModelsChanged();
      setTimeout(fetchCatalog, 500); // Refresh catalog after a short delay
    } catch (e) {
      console.error('Failed to delete model', e);
    } finally {
      setModelToDelete(null);
    }
  };

  const handleDelete = (id: string) => {
    const model = catalog.find(m => m.id === id);
    if (model) setModelToDelete(model);
  };

  // Only fetch catalog ONCE on mount — no 5-second polling.
  // The EventSource handles real-time download updates.
  useEffect(() => {
    fetchCatalog();
  }, [fetchCatalog]);

  // EventSource for real-time download progress
  useEffect(() => {
    const eventSource = new EventSource('/api/models/download/stream');
    eventSource.onmessage = (event) => {
      try {
        const statuses = JSON.parse(event.data) as Array<{
          id: string;
          status: string;
          progress: number;
          error?: string;
        }>;

        // Check for newly completed downloads
        const newlyCompleted = statuses.filter(
          (s) => s.status === 'complete' && !completedIdsRef.current.has(s.id)
        );

        setCatalog((prev) => {
          return prev.map((entry) => {
            const status = statuses.find((s) => s.id === entry.id);
            if (status) {
              // If this download just completed, mark it as installed immediately
              // to prevent any flicker between "Download" and "Installed"
              if (status.status === 'complete') {
                return {
                  ...entry,
                  installed: true,
                  download: undefined, // Clear download state entirely
                };
              }
              return {
                ...entry,
                download: {
                  status: status.status,
                  progress: status.progress,
                  error: status.error,
                },
              };
            }
            return entry;
          });
        });

        // Handle newly completed downloads with a single debounced rescan
        if (newlyCompleted.length > 0) {
          newlyCompleted.forEach((s) => completedIdsRef.current.add(s.id));

          // Debounce: only trigger rescan + refresh once, even if multiple
          // completions arrive close together
          if (modelsChangedTimerRef.current) {
            clearTimeout(modelsChangedTimerRef.current);
          }
          modelsChangedTimerRef.current = setTimeout(() => {
            fetch('/api/models/rescan', { method: 'POST' })
              .then(() => {
                onModelsChanged();
                // Re-fetch catalog once after rescan to get definitive server state
                fetchCatalog();
              })
              .catch((e) => console.error('Rescan failed:', e));
          }, 800);
        }
      } catch (e) {
        console.error('Failed to parse download stream event', e);
      }
    };
    eventSource.onerror = (e) => {
      console.error('EventSource connection error, closing...', e);
      eventSource.close();
    };
    return () => {
      eventSource.close();
      if (modelsChangedTimerRef.current) {
        clearTimeout(modelsChangedTimerRef.current);
      }
    };
  }, [fetchCatalog, onModelsChanged]);

  const startDownload = async (id: string) => {
    // Clear completed tracking for this id so it can be re-downloaded
    completedIdsRef.current.delete(id);
    await fetch('/api/models/download', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ id }),
    });
    fetchCatalog();
  };

  const cancelDownload = async (id: string) => {
    try {
      await fetch(`/api/models/download/cancel/${id}`, {
        method: 'POST',
      });
      fetchCatalog();
    } catch (e) {
      console.error('Failed to cancel download', e);
    }
  };

  // REMOVED: The old useEffect that watched catalog for 'complete' status
  // and called rescan/onModelsChanged. That logic is now handled inside the
  // EventSource handler above, with proper deduplication via completedIdsRef.

  const cardBg = isDark ? '#1E1E1E' : '#FFFFFF';
  const merged = useMemo(() => mergeCatalog(catalog, installedModels), [catalog, installedModels]);

  const otherInstalled = installedModels.filter((m) => m !== activeModel);
  const recommendedModels = useMemo(() => {
    return merged.filter((m) => m.tags.includes('Recommended') && !m.installed);
  }, [merged]);

  const allModelsSorted = useMemo(() => {
    const parseSizeInBytes = (sizeStr: string): number => {
      const lower = sizeStr.toLowerCase();
      const val = parseFloat(lower.replace(/[~gmb\s]/g, ''));
      if (lower.includes('gb')) {
        return val * 1024;
      }
      return val;
    };
    return [...merged].sort((a, b) => {
      return parseSizeInBytes(a.size_label) - parseSizeInBytes(b.size_label);
    });
  }, [merged]);

  const getModelIdByFilename = (filename: string): string | null => {
    const found = merged.find((m) => m.filename === filename);
    return found ? found.id : null;
  };

  if (loading) {
    return <div style={{ color: mutedColor }}>Loading models...</div>;
  }

  const activeModelId = activeModel && activeModel !== 'None' && activeModel !== 'Loading...' ? getModelIdByFilename(activeModel) : null;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '36px', maxWidth: '100%' }}>
      {/* Active model — horizontal bar */}
      <section>
        <h2 style={{ margin: '0 0 12px 0', color: textColor, fontSize: '13px', fontWeight: 600, textTransform: 'uppercase', letterSpacing: '0.5px' }}>
          Active model
        </h2>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: '16px',
            padding: '18px 24px',
            borderRadius: '14px',
            border: '1px solid #FF6B35',
            background: isDark ? '#1E1E1E' : '#FFFAF8',
            width: '100%',
            boxSizing: 'border-box',
          }}
        >
          <span
            style={{
              width: '10px',
              height: '10px',
              borderRadius: '50%',
              background: '#22C55E',
              flexShrink: 0,
              boxShadow: '0 0 0 4px rgba(34, 197, 94, 0.2)',
            }}
          />
          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ color: textColor, fontWeight: 600, fontSize: '16px', wordBreak: 'break-all' }}>
              {activeModel && activeModel !== 'None' && activeModel !== 'Loading...' ? activeModel : 'No model loaded'}
            </div>
            <div style={{ color: '#22C55E', fontSize: '13px', fontWeight: 500, marginTop: '4px' }}>
              Running now in chat
            </div>
          </div>
          {activeModelId && activeModelId !== 'smollm2-360m' && (
            <button
              onClick={() => handleDelete(activeModelId)}
              title="Delete this model"
              style={{
                padding: '8px 12px',
                borderRadius: '8px',
                border: 'none',
                background: '#FF113320',
                color: '#FF1133',
                cursor: 'pointer',
                display: 'flex',
                alignItems: 'center',
                gap: '6px',
                fontWeight: 500,
                flexShrink: 0
              }}
            >
              <TrashIcon /> Delete
            </button>
          )}
        </div>
      </section>

      {/* Other installed — horizontal row */}
      {otherInstalled.length > 0 && (
        <section>
          <h2 style={{ margin: '0 0 12px 0', color: textColor, fontSize: '13px', fontWeight: 600, textTransform: 'uppercase', letterSpacing: '0.5px' }}>
            Installed on this device
          </h2>
          <div
            style={{
              display: 'flex',
              gap: '12px',
              overflowX: 'auto',
              paddingBottom: '4px',
            }}
          >
            {otherInstalled.map((name) => {
              const modelId = getModelIdByFilename(name);
              return (
                <div
                  key={name}
                  style={{
                    flexShrink: 0,
                    padding: '12px 18px',
                    borderRadius: '10px',
                    border: `1px solid ${borderColor}`,
                    background: cardBg,
                    minWidth: '220px',
                    maxWidth: '300px',
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: '12px'
                  }}
                >
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ color: textColor, fontWeight: 500, fontSize: '14px', wordBreak: 'break-all' }}>{name}</div>
                    <div style={{ color: mutedColor, fontSize: '12px', marginTop: '4px' }}>Installed</div>
                  </div>
                  {modelId && modelId !== 'smollm2-360m' && (
                    <button
                      onClick={() => handleDelete(modelId)}
                      title="Delete this model"
                      style={{
                        padding: '6px',
                        borderRadius: '6px',
                        border: 'none',
                        background: '#FF113320',
                        color: '#FF1133',
                        cursor: 'pointer',
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'center',
                        flexShrink: 0
                      }}
                    >
                      <TrashIcon />
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Recommended — download grid */}
      <section>
        <h2 style={{ margin: '0 0 8px 0', color: textColor, fontSize: '18px', fontWeight: 600 }}>
          Recommended models
        </h2>
        <p style={{ margin: '0 0 20px 0', color: mutedColor, fontSize: '14px' }}>
          Highly-optimized models selected specifically for your hardware capability.
        </p>
        {recommendedModels.length === 0 ? (
          <p style={{ color: mutedColor, fontSize: '14px', margin: 0 }}>All recommended models are already installed.</p>
        ) : (
          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))',
              gap: '20px',
              width: '100%',
            }}
          >
            {recommendedModels.map((item) => (
              <CatalogCard
                key={item.id}
                item={item}
                isDark={isDark}
                textColor={textColor}
                mutedColor={mutedColor}
                borderColor={borderColor}
                cardBg={isDark ? '#1C1C1C' : '#FFFFFF'}
                onDownload={startDownload}
                onDelete={handleDelete}
                onCancelDownload={cancelDownload}
                totalMemory={totalMemory}
              />
            ))}
          </div>
        )}
      </section>

      {/* All models sorted — download grid */}
      <section style={{ marginTop: '12px' }}>
        <h2 style={{ margin: '0 0 8px 0', color: textColor, fontSize: '18px', fontWeight: 600 }}>
          All downloadable models
        </h2>
        <p style={{ margin: '0 0 20px 0', color: mutedColor, fontSize: '14px' }}>
          Sorted by size/weight (smallest to largest). Download a model to <code style={{ fontSize: '13px' }}>models/</code> to begin using it.
        </p>
        <div
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))',
            gap: '20px',
            width: '100%',
          }}
        >
          {allModelsSorted.map((item) => (
            <CatalogCard
              key={item.id}
              item={item}
              isDark={isDark}
              textColor={textColor}
              mutedColor={mutedColor}
              borderColor={borderColor}
              cardBg={isDark ? '#1C1C1C' : '#FFFFFF'}
              onDownload={startDownload}
              onDelete={handleDelete}
              onCancelDownload={cancelDownload}
              totalMemory={totalMemory}
            />
          ))}
        </div>
      </section>
      
      {/* Delete Model Modal */}
      {modelToDelete && (
        <div style={{ position: 'fixed', inset: 0, zIndex: 9999, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div style={{ position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.5)' }} onClick={() => setModelToDelete(null)} />
          <div style={{
            position: 'relative',
            background: isDark ? '#222222' : '#FFFFFF',
            borderRadius: '16px',
            padding: '24px',
            width: '90%',
            maxWidth: '400px',
            boxShadow: '0 20px 40px rgba(0,0,0,0.4)',
            animation: 'scaleIn 0.2s ease-out'
          }}>
            <h2 style={{ margin: '0 0 16px 0', fontSize: '18px', fontWeight: 600, color: textColor }}>Delete Model</h2>
            <p style={{ margin: '0 0 16px 0', fontSize: '14px', color: mutedColor }}>
              Are you sure you want to delete <strong style={{ color: textColor }}>{modelToDelete.name}</strong>? This will remove its files from disk.
            </p>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '12px' }}>
              <button onClick={() => setModelToDelete(null)} style={{
                padding: '10px 20px', borderRadius: '24px', border: `1px solid ${borderColor}`,
                background: 'transparent', color: textColor, fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Cancel</button>
              <button onClick={confirmDeleteModel} style={{
                padding: '10px 20px', borderRadius: '24px', border: 'none',
                background: '#FF1133', color: '#FFF', fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Delete</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
