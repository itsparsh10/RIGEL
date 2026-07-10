import React, { useState, useRef, useEffect } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { Prism as SyntaxHighlighter } from 'react-syntax-highlighter';
import { vscDarkPlus } from 'react-syntax-highlighter/dist/esm/styles/prism';
import { motion, AnimatePresence } from 'framer-motion';
import { ModelsPanel } from '../models/ModelsPanel';
import { SecurityModal, PrivacyModal, HelpCenterModal } from './InfoModals';
import { useTheme } from '../../context/useTheme';
import type { ThemeMode } from '../../context/theme-context';

// ─── Types ────────────────────────────────────────────────────────────────────
type MessageAttachment = {
  type: 'pdf' | 'image';
  name: string;
  previewUrl?: string;
  docId?: string;
};

type Message = {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  attachments?: MessageAttachment[];
  llmContext?: string;
};

type Project = {
  id: string;
  name: string;
};

type ChatSession = {
  id: string;
  projectId: string | null;
  name: string;
  messages: Message[];
  updatedAt: number;
  isPinned?: boolean;
};

type ViewType = 'chat' | 'documents' | 'models' | 'tools' | 'security' | 'privacy' | 'help';

type AttachmentStatus = 'idle' | 'uploading' | 'ready' | 'error';

const sleep = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));

async function pollDocumentReady(docId: string, maxAttempts = 150): Promise<void> {
  for (let i = 0; i < maxAttempts; i++) {
    const res = await fetch(`/embedding/status/${docId}`);
    const data = await res.json();
    if (data.status === 'ready') return;
    if (data.status === 'error') throw new Error(data.error || 'Document processing failed');
    await sleep(400);
  }
  throw new Error('Document processing timed out');
}

async function fetchDocumentsList(): Promise<DocumentItem[]> {
  const res = await fetch('/embedding/documents');
  if (!res.ok) return [];
  const data = await res.json();
  if (Array.isArray(data)) return data;
  if (data?.success && Array.isArray(data.data)) return data.data;
  return [];
}

function fileTypeLabel(fileType?: string, filename?: string): string {
  const ext = filename?.split('.').pop()?.toLowerCase();
  const t = (fileType || ext || '').toLowerCase();
  if (!t) return 'File';
  if (t.includes('pdf') || ext === 'pdf') return 'PDF';
  if (t.includes('image') || ['png', 'jpg', 'jpeg', 'gif', 'webp'].includes(t)) return 'Image';
  if (t.includes('xls') || ext === 'xlsx' || ext === 'xls') return 'Excel';
  if (t === 'md' || ext === 'md') return 'Markdown';
  if (t.includes('text') || t === 'txt' || ext === 'txt') return 'Text';
  return t.toUpperCase();
}

function formatRelativeDate(isoOrDate: string): string {
  const date = new Date(isoOrDate);
  if (isNaN(date.getTime())) return isoOrDate;
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));
  if (diffDays <= 0) return 'Today';
  if (diffDays === 1) return 'Yesterday';
  if (diffDays < 7) return `${diffDays} days ago`;
  if (diffDays < 30) return `${Math.floor(diffDays / 7)} week${Math.floor(diffDays / 7) > 1 ? 's' : ''} ago`;
  if (diffDays < 365) return `${Math.floor(diffDays / 30)} month${Math.floor(diffDays / 30) > 1 ? 's' : ''} ago`;
  return `${Math.floor(diffDays / 365)} year${Math.floor(diffDays / 365) > 1 ? 's' : ''} ago`;
}

function isModelMemoryInsufficient(filename: string, totalMemory?: number) {
  if (!totalMemory) return false;
  const name = filename.toLowerCase();
  let requiredRam = 0;
  if (name.includes('14b') || name.includes('32b')) {
    requiredRam = 10 * 1024 * 1024 * 1024;
  } else if (name.includes('7b') || name.includes('8b')) {
    requiredRam = 6 * 1024 * 1024 * 1024;
  } else if (name.includes('3b')) {
    requiredRam = 3 * 1024 * 1024 * 1024;
  } else if (name.includes('1.5b')) {
    requiredRam = 1.8 * 1024 * 1024 * 1024;
  } else if (name.includes('1b')) {
    requiredRam = 1.5 * 1024 * 1024 * 1024;
  } else if (name.includes('0.5b')) {
    requiredRam = 1.0 * 1024 * 1024 * 1024;
  }
  return requiredRam > totalMemory;
}

const SpinnerIcon = ({ size = 16, color = '#FFF' }: { size?: number; color?: string }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" style={{ animation: 'spin 0.8s linear infinite' }}>
    <circle cx="12" cy="12" r="10" fill="none" stroke={color} strokeWidth="3" strokeDasharray="31.4 31.4" strokeLinecap="round" opacity="0.9" />
  </svg>
);

function buildImageContextBlock(ctx: {
  description: string;
  detected_elements?: string[];
  metadata_summary?: string;
  extracted_text?: string;
}): string {
  const lines = [
    '[IMAGE CONTEXT]',
    `Metadata: ${ctx.metadata_summary || 'unknown'}`,
  ];
  if (ctx.extracted_text) {
    lines.push(`Extracted Text:\n${ctx.extracted_text}`);
  }
  if (ctx.detected_elements?.length) {
    lines.push(`Elements: ${ctx.detected_elements.join(', ')}`);
  }
  lines.push(`Description: ${ctx.description}`);
  lines.push('[/IMAGE CONTEXT]');
  return lines.join('\n');
}

const isVisionModel = (name: string) => {
  const n = name.toLowerCase();
  return (
    n.includes('llava') || n.includes('vision') || n.includes('qwen2-vl') ||
    n.includes('qwen-vl') || n.includes('-vl') || n.includes('_vl') ||
    n.includes('bakllava') || n.includes('moondream') || (n.includes('gemma3') && n.includes('vision'))
  );
};

const CHAT_SYSTEM_PROMPT = `You are an incredibly capable, intelligent, and helpful AI assistant (similar to ChatGPT or Gemini). Your primary goal is to provide amazing, thoughtful, and highly conversational responses. 

## Guidelines
- Be natural, engaging, and highly conversational.
- Give clear, well-structured answers using ## and ### headings, bullet points, and **bold** text where appropriate.
- Use fenced code blocks with correct language tags for all code.

## Additional Context
Sometimes you may be provided with additional context, memories, or file attachments below your prompt. Treat these gracefully as helpful context, not as strict constraints. If the context is empty or irrelevant to the user's message, simply ignore it and respond naturally as a world-class AI. Do NOT mention your rules or memory constraints in your responses.`;

const IMAGE_DESCRIBE_PROMPT = `The user uploaded an image without a specific question. Based ONLY on the image context below:
1. Briefly describe what you see (2-4 bullet points)
2. End by asking: **"What would you like me to help you with regarding this image?"**
Do NOT discuss unrelated topics. Do NOT answer questions that weren't asked.`;

function buildScopedApiHistory(
  prior: Message[],
  isNewAttachment: boolean,
): Array<{ role: string; content: string }> {
  if (isNewAttachment) {
    return [];
  }

  let attachIdx = -1;
  for (let i = prior.length - 1; i >= 0; i--) {
    const m = prior[i];
    if (m.role === 'user' && (m.llmContext || m.attachments?.length)) {
      attachIdx = i;
      break;
    }
  }

  const slice = attachIdx >= 0 ? prior.slice(attachIdx) : prior;
  return slice.map(m => ({
    role: m.role,
    content: m.role === 'assistant' ? m.content : buildApiMessageContent(m, false),
  }));
}

function extractDocId(context: string): string | undefined {
  const match = context.match(/doc_id=([a-f0-9-]+)/i);
  return match?.[1];
}

async function createImageThumbnail(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const canvas = document.createElement('canvas');
        const max = 240;
        let w = img.width;
        let h = img.height;
        if (w > h) {
          if (w > max) { h = (h * max) / w; w = max; }
        } else if (h > max) {
          w = (w * max) / h; h = max;
        }
        canvas.width = w;
        canvas.height = h;
        canvas.getContext('2d')?.drawImage(img, 0, 0, w, h);
        resolve(canvas.toDataURL('image/jpeg', 0.85));
      };
      img.onerror = reject;
      img.src = reader.result as string;
    };
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

function serializeChatForApi(chat: ChatSession) {
  return {
    ...chat,
    messages: chat.messages.map(m => ({
      id: m.id,
      role: m.role,
      content: serializeMessageForDb(m),
    })),
  };
}

function buildApiMessageContent(msg: Message, includeLlmContext: boolean): string {
  if (msg.role === 'assistant') return msg.content;
  const text = msg.content?.trim() || '';
  if (includeLlmContext && msg.llmContext) {
    return text ? `${text}\n\n${msg.llmContext}` : msg.llmContext;
  }
  return text;
}

function serializeMessageForDb(msg: Message): string | { content: string; attachments?: MessageAttachment[]; llmContext?: string } {
  if (msg.role === 'assistant' || (!msg.attachments?.length && !msg.llmContext)) {
    return msg.content;
  }
  return {
    content: msg.content,
    attachments: msg.attachments,
    llmContext: msg.llmContext,
  };
}

function normalizeMessageFromDb(raw: { id: string; role: string; content: unknown }): Message {
  const base = { id: raw.id, role: raw.role as 'user' | 'assistant' };
  const c = raw.content;

  if (typeof c === 'object' && c !== null && !Array.isArray(c)) {
    const obj = c as { content?: string; attachments?: MessageAttachment[]; llmContext?: string };
    return {
      ...base,
      content: obj.content || '',
      attachments: obj.attachments,
      llmContext: obj.llmContext,
    };
  }

  if (typeof c === 'string') {
    if (c.includes('[DOCUMENT CONTEXT:') || c.includes('[IMAGE CONTEXT')) {
      let display = c;
      let llmContext: string | undefined;
      const attachments: MessageAttachment[] = [];

      const docIdx = c.indexOf('[DOCUMENT CONTEXT:');
      const imgIdx = c.indexOf('[IMAGE CONTEXT');
      const ctxIdx = docIdx >= 0 ? docIdx : imgIdx;

      if (ctxIdx >= 0) {
        llmContext = c.slice(ctxIdx).trim();
        display = c.slice(0, ctxIdx).trim();

        if (docIdx >= 0) {
          const nameMatch = llmContext.match(/filename="([^"]+)"/);
          const idMatch = llmContext.match(/doc_id=([a-f0-9-]+)/i);
          attachments.push({
            type: 'pdf',
            name: nameMatch?.[1] || 'Document.pdf',
            docId: idMatch?.[1],
          });
        } else {
          attachments.push({ type: 'image', name: 'Image' });
        }
      }

      return {
        ...base,
        content: display,
        attachments: attachments.length ? attachments : undefined,
        llmContext,
      };
    }
    return { ...base, content: c };
  }

  return { ...base, content: String(c) };
}

const PdfFileIcon = () => (
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5">
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
    <polyline points="14 2 14 8 20 8" />
    <line x1="16" y1="13" x2="8" y2="13" />
    <line x1="16" y1="17" x2="8" y2="17" />
  </svg>
);

function UserMessageBubble({
  msg,
  isDark,
  textColor,
}: {
  msg: Message;
  isDark: boolean;
  textColor: string;
}) {
  const cardBg = isDark ? '#1A1A1A' : '#FFFFFF';
  const cardBorder = isDark ? '#333' : '#E0E0E0';

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', alignItems: 'flex-end' }}>
      {msg.attachments?.map((att, i) => (
        <div
          key={i}
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: '10px',
            padding: att.type === 'image' && att.previewUrl ? '4px' : '10px 14px',
            background: cardBg,
            border: `1px solid ${cardBorder}`,
            borderRadius: '12px',
            maxWidth: '280px',
            overflow: 'hidden',
          }}
        >
          {att.type === 'image' && att.previewUrl ? (
            <img
              src={att.previewUrl}
              alt={att.name}
              style={{
                width: '100%',
                maxWidth: '240px',
                maxHeight: '180px',
                objectFit: 'cover',
                borderRadius: '8px',
                display: 'block',
              }}
            />
          ) : (
            <>
              <div style={{
                width: '36px', height: '36px', borderRadius: '8px', flexShrink: 0,
                background: isDark ? '#2A2A2A' : '#F0F0F0',
                display: 'flex', alignItems: 'center', justifyContent: 'center',
                color: '#E53935',
              }}>
                <PdfFileIcon />
              </div>
              <div style={{ minWidth: 0 }}>
                <div style={{
                  fontSize: '13px', fontWeight: 500, color: textColor,
                  overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
                }}>
                  {att.name}
                </div>
                <div style={{ fontSize: '11px', color: isDark ? '#888' : '#666', marginTop: '2px' }}>
                  PDF
                </div>
              </div>
            </>
          )}
        </div>
      ))}
      {msg.content?.trim() && (
        <span style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>{msg.content}</span>
      )}
    </div>
  );
}

function ThinkingIndicator({ isDark }: { isDark: boolean }) {
  const dotColor = isDark ? '#8E8E8E' : '#6B6B6B';
  return (
    <motion.div
      initial={{ opacity: 0, y: 4 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, transition: { duration: 0.2 } }}
      style={{ display: 'flex', alignItems: 'center', gap: '16px', alignSelf: 'flex-start', width: '100%' }}
    >
      <div style={{
        width: '32px', height: '32px', borderRadius: '4px', flexShrink: 0,
        display: 'flex', alignItems: 'center', justifyContent: 'center',
      }}>
        <ProjectLogo size={24} />
      </div>
      <motion.div
        animate={{ opacity: [0.35, 1, 0.35], scale: [0.88, 1.12, 0.88] }}
        transition={{ repeat: Infinity, duration: 1.35, ease: 'easeInOut' }}
        style={{
          width: '12px', height: '12px', borderRadius: '50%',
          background: dotColor, flexShrink: 0,
        }}
      />
    </motion.div>
  );
}

function AttachmentInputCard({
  file,
  status,
  error,
  isDark,
  onRemove,
}: {
  file: File;
  status: AttachmentStatus;
  error?: string | null;
  isDark: boolean;
  onRemove: () => void;
}) {
  const isImage = file.type.startsWith('image/');
  const cardBg = isDark ? '#2A2A2A' : '#F7F7F7';
  const border = isDark ? '#3A3A3A' : '#E5E5E5';
  const textColor = isDark ? '#F0F0F0' : '#1A1A1A';
  const muted = isDark ? '#999' : '#666';
  const isProcessing = status === 'uploading';

  if (isImage) {
    return (
      <div style={{ position: 'relative', width: '120px', height: '120px', marginBottom: '12px', borderRadius: '12px', overflow: 'hidden' }}>
        <img src={URL.createObjectURL(file)} alt={file.name} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />
        {isProcessing && (
          <div style={{
            position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.45)',
            display: 'flex', alignItems: 'center', justifyContent: 'center',
          }}>
            <SpinnerIcon size={28} color="#FFF" />
          </div>
        )}
        {status === 'error' && (
          <div style={{
            position: 'absolute', inset: 0, background: 'rgba(220,38,38,0.75)',
            display: 'flex', alignItems: 'center', justifyContent: 'center',
            color: '#FFF', fontSize: '11px', padding: '8px', textAlign: 'center',
          }}>
            {error || 'Failed'}
          </div>
        )}
        <button onClick={onRemove} style={{
          position: 'absolute', top: '6px', right: '6px',
          background: 'rgba(255,255,255,0.92)', border: 'none', borderRadius: '50%',
          width: '22px', height: '22px', cursor: 'pointer', fontSize: '13px', lineHeight: 1,
        }}>×</button>
      </div>
    );
  }

  return (
    <div style={{
      display: 'inline-flex', alignItems: 'center', gap: '12px',
      padding: '10px 14px', marginBottom: '12px',
      background: cardBg, border: `1px solid ${border}`,
      borderRadius: '14px', maxWidth: '320px', position: 'relative',
      opacity: isProcessing ? 0.92 : 1,
      transition: 'opacity 0.3s ease',
    }}>
      <div style={{
        width: '40px', height: '40px', borderRadius: '8px', flexShrink: 0,
        background: '#E53935', display: 'flex', alignItems: 'center', justifyContent: 'center',
        position: 'relative',
      }}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#FFF" strokeWidth="2">
          <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
          <polyline points="14 2 14 8 20 8" />
        </svg>
        {isProcessing && (
          <div style={{
            position: 'absolute', inset: 0, borderRadius: '8px',
            background: 'rgba(0,0,0,0.35)',
            display: 'flex', alignItems: 'center', justifyContent: 'center',
          }}>
            <SpinnerIcon size={18} color="#FFF" />
          </div>
        )}
      </div>
      <div style={{ minWidth: 0, flex: 1 }}>
        <div style={{
          fontSize: '13px', fontWeight: 500, color: textColor,
          overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
        }}>
          {file.name}
        </div>
        <div style={{ fontSize: '11px', color: muted, marginTop: '2px' }}>
          {fileTypeLabel(undefined, file.name)}
        </div>
      </div>
      {status === 'error' && (
        <span style={{ fontSize: '10px', color: '#EF4444' }}>{error || 'Error'}</span>
      )}
      <button onClick={onRemove} style={{
        background: 'transparent', border: 'none', cursor: 'pointer',
        color: muted, fontSize: '16px', padding: '0 2px', lineHeight: 1,
      }}>×</button>
    </div>
  );
}

// ─── SVG Icons ────────────────────────────────────────────────────────────────

const ActivityIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="22 12 18 12 15 21 9 3 6 12 2 12"></polyline>
  </svg>
);

const CopyIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect>
    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path>
  </svg>
);

const CheckIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="20 6 9 17 4 12"></polyline>
  </svg>
);

const PinIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M12 17v5"></path>
    <path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"></path>
  </svg>
);

const PinFilledIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M12 17v5"></path>
    <path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"></path>
  </svg>
);

const MoreHorizontalIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="1"></circle>
    <circle cx="19" cy="12" r="1"></circle>
    <circle cx="5" cy="12" r="1"></circle>
  </svg>
);

const ShareIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8"></path>
    <polyline points="16 6 12 2 8 6"></polyline>
    <line x1="12" y1="2" x2="12" y2="15"></line>
  </svg>
);

const UserPlusIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M16 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"></path>
    <circle cx="8.5" cy="7" r="4"></circle>
    <line x1="20" y1="8" x2="20" y2="14"></line>
    <line x1="23" y1="11" x2="17" y2="11"></line>
  </svg>
);

const ArchiveIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="21 8 21 21 3 21 3 8"></polyline>
    <rect x="1" y="3" width="22" height="5"></rect>
    <line x1="10" y1="12" x2="14" y2="12"></line>
  </svg>
);

const TrashIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="3 6 5 6 21 6"></polyline>
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>
  </svg>
);

const EditIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"></path>
    <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"></path>
  </svg>
);

const PlusIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <line x1="12" y1="5" x2="12" y2="19"></line>
    <line x1="5" y1="12" x2="19" y2="12"></line>
  </svg>
);

const PlusCircleIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="10" />
    <line x1="12" y1="8" x2="12" y2="16" />
    <line x1="8" y1="12" x2="16" y2="12" />
  </svg>
);

const SearchIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="11" cy="11" r="8" />
    <line x1="21" y1="21" x2="16.65" y2="16.65" />
  </svg>
);

const StackIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <rect x="2" y="2" width="20" height="8" rx="2" ry="2" />
    <rect x="2" y="14" width="20" height="8" rx="2" ry="2" />
    <line x1="6" y1="6" x2="6.01" y2="6" />
    <line x1="6" y1="18" x2="6.01" y2="18" />
  </svg>
);

const AppsIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <rect x="3" y="3" width="7" height="7" rx="1.5" />
    <rect x="14" y="3" width="7" height="7" rx="1.5" />
    <rect x="3" y="14" width="7" height="7" rx="1.5" />
    <rect x="14" y="14" width="7" height="7" rx="1.5" />
  </svg>
);

const FolderIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
  </svg>
);

const DocumentIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
    <polyline points="14 2 14 8 20 8" />
    <line x1="16" y1="13" x2="8" y2="13" />
    <line x1="16" y1="17" x2="8" y2="17" />
    <polyline points="10 9 9 9 8 9" />
  </svg>
);

const BrainIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M9.5 2A2.5 2.5 0 0 1 12 4.5v15a2.5 2.5 0 0 1-4.96.44 2.5 2.5 0 0 1-2.96-3.08 3 3 0 0 1-.34-5.58 2.5 2.5 0 0 1 1.32-4.24 2.5 2.5 0 0 1 1.98-3A2.5 2.5 0 0 1 9.5 2Z" />
    <path d="M14.5 2A2.5 2.5 0 0 0 12 4.5v15a2.5 2.5 0 0 0 4.96.44 2.5 2.5 0 0 0 2.96-3.08 3 3 0 0 0 .34-5.58 2.5 2.5 0 0 0-1.32-4.24 2.5 2.5 0 0 0-1.98-3A2.5 2.5 0 0 0 14.5 2Z" />
  </svg>
);

const CubeIcon = ({ size = 20 }: { size?: number }) => (
  <svg xmlns="http://www.w3.org/2000/svg" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z" />
    <polyline points="3.27 6.96 12 12.01 20.73 6.96" />
    <line x1="12" y1="22.08" x2="12" y2="12" />
  </svg>
);



const HelpIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="10" />
    <path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3" />
    <line x1="12" y1="17" x2="12.01" y2="17" />
  </svg>
);


const ChevronDownIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="6 9 12 15 18 9" />
  </svg>
);

const MicIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z" />
    <path d="M19 10v2a7 7 0 0 1-14 0v-2" />
    <line x1="12" y1="19" x2="12" y2="22" />
  </svg>
);

const SendIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="currentColor" style={{ transform: 'rotate(-90deg)' }}>
    <path fill="currentColor" d="M12 18v4h4v-4h-4ZM16 14v4h4v-4h-4ZM20 10v4h4v-4h-4ZM16 6v4h4V6h-4ZM12 2v4h4V2h-4ZM12 10v4h4v-4h-4ZM8 10v4h4v-4H8ZM4 10v4h4v-4H4ZM0 10v4h4v-4H0Z" />
  </svg>
);

const StopIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
    <rect x="6" y="6" width="12" height="12" rx="2" />
  </svg>
);

const SunIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <circle cx="12" cy="12" r="5" />
    <line x1="12" y1="1" x2="12" y2="3" />
    <line x1="12" y1="21" x2="12" y2="23" />
    <line x1="4.22" y1="4.22" x2="5.64" y2="5.64" />
    <line x1="18.36" y1="18.36" x2="19.78" y2="19.78" />
    <line x1="1" y1="12" x2="3" y2="12" />
    <line x1="21" y1="12" x2="23" y2="12" />
    <line x1="4.22" y1="19.78" x2="5.64" y2="18.36" />
    <line x1="18.36" y1="5.64" x2="19.78" y2="4.22" />
  </svg>
);

const MoonIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
  </svg>
);

const MonitorIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <rect x="2" y="3" width="20" height="14" rx="2" />
    <line x1="8" y1="21" x2="16" y2="21" />
    <line x1="12" y1="17" x2="12" y2="21" />
  </svg>
);

// New Icons for User Menu
const LockIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect><path d="M7 11V7a5 5 0 0 1 10 0v4"></path></svg>
);

const ShieldIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"></path><polyline points="9 12 11 14 15 10"></polyline></svg>
);


// New Icons for Search Palette
const IncognitoIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M22 10v6M2 10l1.5-5.8A3 3 0 0 1 6.4 2h11.2a3 3 0 0 1 2.9 2.2l1.5 5.8"></path><path d="M2 10h20"></path><path d="M14 16a2 2 0 1 1 4 0 2 2 0 0 1-4 0z"></path><path d="M6 16a2 2 0 1 1 4 0 2 2 0 0 1-4 0z"></path><path d="M10 16h4"></path></svg>
);
const ListIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><line x1="8" y1="6" x2="21" y2="6"></line><line x1="8" y1="12" x2="21" y2="12"></line><line x1="8" y1="18" x2="21" y2="18"></line><line x1="3" y1="6" x2="3.01" y2="6"></line><line x1="3" y1="12" x2="3.01" y2="12"></line><line x1="3" y1="18" x2="3.01" y2="18"></line></svg>
);
const FolderPlusIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"></path><line x1="12" y1="11" x2="12" y2="17"></line><line x1="9" y1="14" x2="15" y2="14"></line></svg>
);
const RobotIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="11" width="18" height="10" rx="2"></rect><circle cx="12" cy="5" r="2"></circle><path d="M12 7v4"></path><line x1="8" y1="16" x2="8" y2="16"></line><line x1="16" y1="16" x2="16" y2="16"></line></svg>
);
const LibraryIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"></path><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"></path></svg>
);
const GridIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="3" width="7" height="7"></rect><rect x="14" y="3" width="7" height="7"></rect><rect x="14" y="14" width="7" height="7"></rect><rect x="3" y="14" width="7" height="7"></rect></svg>
);
const PlugIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M12 22v-5"></path><path d="M9 8V2"></path><path d="M15 8V2"></path><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"></path></svg>
);
const ArrowDownIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><line x1="12" y1="5" x2="12" y2="19"></line><polyline points="19 12 12 19 5 12"></polyline></svg>
);
const ArrowUpIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><line x1="12" y1="19" x2="12" y2="5"></line><polyline points="5 12 12 5 19 12"></polyline></svg>
);

const SidebarToggleIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
    <rect x="3" y="3" width="18" height="18" rx="2" ry="2" />
    <line x1="9" y1="3" x2="9" y2="21" />
  </svg>
);

const ChevronsUpDownIcon = () => (
  <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
    <polyline points="7 15 12 20 17 15" />
    <polyline points="7 9 12 4 17 9" />
  </svg>
);
// ─── Project Logo ─────────────────────────────────────────────────────────────
function ProjectLogo({ size = 40, isError = false }: { size?: number, isError?: boolean }) {
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" fill="none" xmlns="http://www.w3.org/2000/svg">
      <rect x="5" y="5" width="90" height="90" rx="25" fill="#FFFFFF" />
      <rect x="65" y="15" width="6" height="15" fill="#000000" />
      <rect x="65" y="15" width="6" height="4" fill="#F26122" />

      <rect x="25" y="30" width="50" height="70" fill="#000000" />
      <rect x="28" y="33" width="44" height="67" fill="#F26122" />

      <rect x="32" y="38" width="36" height="30" fill="#FFCDBA" />
      <rect x="35" y="41" width="30" height="24" fill="#FFFFFF" />

      <rect x="42" y="45" width="4" height="6" fill="#000000" />
      <rect x="54" y="45" width="4" height="6" fill="#000000" />

      {!isError ? (
        <>
          <rect x="40" y="52" width="6" height="2" fill="#FFBFE1" />
          <rect x="54" y="52" width="6" height="2" fill="#FFBFE1" />
          <rect x="44" y="56" width="12" height="2" fill="#000000" />
          <rect x="44" y="54" width="2" height="2" fill="#000000" />
          <rect x="54" y="54" width="2" height="2" fill="#000000" />
        </>
      ) : (
        <>
          <rect x="44" y="54" width="12" height="2" fill="#000000" />
          <rect x="44" y="56" width="2" height="2" fill="#000000" />
          <rect x="54" y="56" width="2" height="2" fill="#000000" />
        </>
      )}

      <rect x="62" y="74" width="8" height="2" fill="#000000" />
      <rect x="65" y="71" width="2" height="8" fill="#000000" />

      <circle cx="38" cy="75" r="5" fill="#000000" />
    </svg>
  );
}

// ─── Colors ───────────────────────────────────────────────────────────────────
const colors = {
  dark: {
    background: '#121212',
    sidebar: '#121212',
    border: '#333333',
    text: '#FFFFFF',
    textSecondary: '#999999',
    surface: '#1A1A1A',
    surfaceHover: 'rgba(255,255,255,0.06)',
    surfaceActive: 'rgba(255,255,255,0.12)',
    primary: '#3B82F6',
    muted: '#999999',
  },
  light: {
    background: '#FFFFFF',
    sidebar: '#FFFFFF',
    border: '#E5E5E5',
    text: '#000000',
    textSecondary: '#666666',
    surface: '#F5F5F5',
    surfaceHover: 'rgba(0,0,0,0.04)',
    surfaceActive: 'rgba(0,0,0,0.08)',
    primary: '#3B82F6',
    muted: '#666666',
  },
};

// ─── Popovers ─────────────────────────────────────────────────────────────────

function UserMenu({
  onClose, isDark, theme, setTheme, isSidebarPinned, setActiveView,
  userName, setUserName, openSecurity, openPrivacy, openHelp
}: {
  onClose: () => void, isDark: boolean, theme: ThemeMode, setTheme: (t: ThemeMode) => void,
  isSidebarPinned: boolean, setActiveView: (view: ViewType) => void,
  userName: string, setUserName: (name: string) => void,
  openSecurity: () => void, openPrivacy: () => void, openHelp: () => void
}) {
  const [isEditingName, setIsEditingName] = useState(false);
  const [tempName, setTempName] = useState(userName);

  const c = isDark ? colors.dark : colors.light;

  const MenuItem = ({ icon, label, onClick }: { icon: React.ReactNode, label: string, onClick?: () => void }) => (
    <button
      onClick={onClick}
      style={{
        display: 'flex', alignItems: 'center', gap: '12px',
        width: '100%', padding: '10px 16px',
        background: 'transparent', border: 'none',
        color: c.text, fontSize: '14px', fontWeight: 400,
        cursor: 'pointer', textAlign: 'left',
        transition: 'background 0.2s',
      }}
      onMouseEnter={e => e.currentTarget.style.background = c.surfaceHover}
      onMouseLeave={e => e.currentTarget.style.background = 'transparent'}
    >
      <span style={{ color: c.textSecondary }}>{icon}</span>
      <span>{label}</span>
    </button>
  );

  const ThemeButton = ({ icon, active, onClick }: { icon: React.ReactNode, active: boolean, onClick: () => void }) => (
    <button
      onClick={onClick}
      style={{
        display: 'flex', alignItems: 'center', justifyContent: 'center',
        width: '36px', height: '36px',
        background: active ? (isDark ? '#333' : '#FFF') : 'transparent',
        border: active ? `1px solid ${c.border}` : '1px solid transparent',
        borderRadius: '8px',
        color: active ? c.text : c.textSecondary,
        cursor: 'pointer',
        boxShadow: active && !isDark ? '0 1px 3px rgba(0,0,0,0.1)' : 'none',
      }}
    >
      {icon}
    </button>
  );

  return (
    <>
      <div onClick={onClose} style={{ position: 'fixed', inset: 0, zIndex: 900 }} />
      <div style={{
        position: 'absolute',
        bottom: '16px',
        left: isSidebarPinned ? '272px' : '72px',
        width: '260px',
        background: isDark ? '#1E1E1E' : '#F9F9F9',
        border: `1px solid ${c.border}`,
        borderRadius: '12px',
        boxShadow: isDark ? '0 8px 24px rgba(0,0,0,0.4)' : '0 8px 24px rgba(0,0,0,0.1)',
        zIndex: 1000,
        display: 'flex', flexDirection: 'column',
        overflow: 'hidden',
        animation: 'scaleIn 0.15s ease-out',
      }}>
        <div style={{ padding: '16px', display: 'flex', gap: '12px', alignItems: 'center' }}>
          <div style={{
            width: '40px', height: '40px', borderRadius: '8px',
            background: isDark ? '#2A2A2A' : '#EBEBEB',
            display: 'flex', alignItems: 'center', justifyContent: 'center',
            fontSize: '13px', fontWeight: 600, color: c.text, textTransform: 'uppercase',
          }}>
            {userName ? userName.slice(0, 2) : 'SS'}
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', overflow: 'hidden', flex: 1 }}>
            {isEditingName ? (
              <input
                autoFocus
                value={tempName}
                onChange={e => setTempName(e.target.value)}
                onBlur={() => {
                  setIsEditingName(false);
                  if (tempName.trim()) setUserName(tempName.trim());
                  else setTempName(userName);
                }}
                onKeyDown={e => {
                  if (e.key === 'Enter') {
                    setIsEditingName(false);
                    if (tempName.trim()) setUserName(tempName.trim());
                    else setTempName(userName);
                  }
                }}
                style={{
                  background: isDark ? '#333' : '#FFF',
                  border: `1px solid ${c.border}`,
                  color: c.text,
                  padding: '2px 6px',
                  borderRadius: '4px',
                  fontSize: '14px',
                  width: '100%',
                }}
              />
            ) : (
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                <span style={{ fontSize: '14px', fontWeight: 500, color: c.text, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>
                  {userName}
                </span>
                <button onClick={() => setIsEditingName(true)} style={{ background: 'none', border: 'none', cursor: 'pointer', color: c.textSecondary, display: 'flex' }}>
                  <EditIcon />
                </button>
              </div>
            )}
          </div>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', padding: '8px 0' }}>
          <MenuItem icon={<LockIcon />} label="Security & Access" onClick={() => { setActiveView('security'); onClose(); }} />
          <MenuItem icon={<ShieldIcon />} label="Privacy" onClick={() => { setActiveView('privacy'); onClose(); }} />
          <MenuItem icon={<HelpIcon />} label="Help Center" onClick={() => { setActiveView('help'); onClose(); }} />
        </div>

        <div style={{
          padding: '12px 16px',
          borderTop: `1px solid ${c.border}`,
          display: 'flex', gap: '8px'
        }}>
          <ThemeButton icon={<SunIcon />} active={theme === 'light'} onClick={() => setTheme('light')} />
          <ThemeButton icon={<MoonIcon />} active={theme === 'dark'} onClick={() => setTheme('dark')} />
          <ThemeButton icon={<MonitorIcon />} active={theme === 'system'} onClick={() => setTheme('system')} />
        </div>
      </div>
    </>
  );
}

type SearchAction = {
  id: string;
  label: string;
  icon: React.ReactNode;
  group: string;
  onSelect: () => void;
};

function SearchPalette({ onClose, isDark, actions }: { onClose: () => void, isDark: boolean, actions: SearchAction[] }) {
  const c = isDark ? colors.dark : colors.light;
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);

  const filteredActions = actions.filter(a => a.label.toLowerCase().includes(query.toLowerCase()));

  // Group actions
  const groupedActions = filteredActions.reduce((acc, action) => {
    if (!acc[action.group]) acc[action.group] = [];
    acc[action.group].push(action);
    return acc;
  }, {} as Record<string, SearchAction[]>);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        setSelectedIndex(prev => (prev + 1) % filteredActions.length);
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        setSelectedIndex(prev => (prev - 1 + filteredActions.length) % filteredActions.length);
      } else if (e.key === 'Enter') {
        e.preventDefault();
        if (filteredActions[selectedIndex]) {
          filteredActions[selectedIndex].onSelect();
          onClose();
        }
      } else if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [filteredActions, selectedIndex, onClose]);

  const PaletteGroup = ({ title, children }: { title: string, children: React.ReactNode }) => (
    <div style={{ marginBottom: '16px' }}>
      <div style={{ fontSize: '12px', fontWeight: 500, color: c.textSecondary, padding: '0 16px', marginBottom: '8px' }}>{title}</div>
      <div style={{ display: 'flex', flexDirection: 'column' }}>{children}</div>
    </div>
  );

  let globalIndex = 0;

  return (
    <>
      <div onClick={onClose} style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.3)', zIndex: 900, animation: 'fadeIn 0.15s ease-out' }} />
      <div style={{
        position: 'fixed',
        top: '15vh',
        left: '50%',
        transform: 'translateX(-50%)',
        width: '100%',
        maxWidth: '600px',
        background: isDark ? '#1E1E1E' : '#FFFFFF',
        borderRadius: '12px',
        boxShadow: '0 20px 40px rgba(0,0,0,0.2)',
        zIndex: 1000,
        display: 'flex', flexDirection: 'column',
        maxHeight: '70vh',
        animation: 'scaleInTop 0.15s ease-out',
        border: `1px solid ${c.border}`,
      }}>
        <div style={{ padding: '16px', borderBottom: `1px solid ${c.border}` }}>
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Start typing..."
            style={{
              width: '100%', background: 'transparent', border: 'none', outline: 'none',
              fontSize: '16px', color: c.text, fontFamily: 'inherit'
            }}
          />
        </div>

        <div style={{ flex: 1, overflowY: 'auto', padding: '16px 0' }}>
          {Object.entries(groupedActions).map(([groupName, groupActions]) => (
            <PaletteGroup key={groupName} title={groupName}>
              {groupActions.map((action) => {
                const currentIndex = globalIndex++;
                const active = currentIndex === selectedIndex;
                return (
                  <div key={action.id}
                    onMouseEnter={() => setSelectedIndex(currentIndex)}
                    onClick={() => { action.onSelect(); onClose(); }}
                    style={{
                      display: 'flex', alignItems: 'center', gap: '12px',
                      padding: '10px 16px',
                      background: active ? c.surfaceHover : 'transparent',
                      color: c.text, fontSize: '14px',
                      cursor: 'pointer',
                    }}>
                    <span style={{ color: active ? c.text : c.textSecondary }}>{action.icon}</span>
                    <span>{action.label}</span>
                  </div>
                );
              })}
            </PaletteGroup>
          ))}
          {filteredActions.length === 0 && (
            <div style={{ padding: '20px', textAlign: 'center', color: c.textSecondary, fontSize: '14px' }}>
              No results found
            </div>
          )}
        </div>

        <div style={{
          padding: '12px 16px', borderTop: `1px solid ${c.border}`,
          display: 'flex', alignItems: 'center', gap: '8px',
          fontSize: '13px', color: c.textSecondary
        }}>
          <span>Use</span>
          <span style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: '20px', height: '20px', background: c.surface, borderRadius: '4px', border: `1px solid ${c.border}` }}><ArrowDownIcon /></span>
          <span style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: '20px', height: '20px', background: c.surface, borderRadius: '4px', border: `1px solid ${c.border}` }}><ArrowUpIcon /></span>
          <span>to navigate</span>
          <span style={{ marginLeft: '12px' }}>Enter to select</span>
        </div>
      </div>
    </>
  );
}

function NewProjectModal({ onClose, onCreate, isDark }: { onClose: () => void, onCreate: (name: string) => void, isDark: boolean }) {
  const c = isDark ? colors.dark : colors.light;
  const [projectName, setProjectName] = useState('');

  const suggestions = [
    { emoji: '📙', label: 'Learning' },
    { emoji: '🔎', label: 'Research' },
    { emoji: '💻', label: 'Coding' },
    { emoji: '💼', label: 'Work' },
    { emoji: '🧡', label: 'Health' },
    { emoji: '🖊️', label: 'Writing' },
  ];

  return (
    <>
      <div onClick={onClose} style={{ position: 'fixed', inset: 0, background: 'rgba(0,0,0,0.4)', zIndex: 1100, animation: 'fadeIn 0.2s cubic-bezier(0.16, 1, 0.3, 1)' }} />
      <div style={{
        position: 'fixed', top: '50%', left: '50%', transform: 'translate(-50%, -50%)',
        width: '100%', maxWidth: '480px',
        background: isDark ? '#1E1E1E' : '#FFFFFF',
        borderRadius: '12px',
        border: `1px solid ${c.border}`,
        boxShadow: '0 20px 40px rgba(0,0,0,0.2)',
        zIndex: 1100,
        padding: '24px',
        display: 'flex', flexDirection: 'column', gap: '24px',
        animation: 'scaleInCenter 0.3s cubic-bezier(0.16, 1, 0.3, 1)',
      }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
          <h2 style={{ fontSize: '18px', fontWeight: 600, color: c.text, margin: 0 }}>Create a new project</h2>
          <p style={{ fontSize: '14px', color: c.textSecondary, margin: 0 }}>Use projects to organize chats.</p>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', border: `1px solid ${c.border}`, borderRadius: '8px', padding: '0 12px', background: isDark ? '#2A2A2A' : '#FAFAFA' }}>
          <div style={{ color: c.textSecondary, marginRight: '8px' }}>
            <svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
              <path d="M12 22C17.5228 22 22 17.5228 22 12C22 6.47715 17.5228 2 12 2C6.47715 2 2 6.47715 2 12C2 13.8214 2.48697 15.5291 3.33782 17L2 21.5L6.5 20.1622C7.97087 21.013 9.6786 21.5 11.5 21.5" />
              <path d="M9 10L9 10.01" /><path d="M15 10L15 10.01" />
              <path d="M12 17C14.2091 17 16 15.2091 16 13H8C8 15.2091 9.79086 17 12 17Z" />
            </svg>
          </div>
          <input
            autoFocus
            placeholder="New Project"
            value={projectName}
            onChange={e => setProjectName(e.target.value)}
            style={{
              flex: 1, border: 'none', background: 'transparent', outline: 'none',
              padding: '10px 0', fontSize: '14px', color: c.text
            }}
          />
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <span style={{ fontSize: '13px', color: c.textSecondary }}>Suggestions</span>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
            {suggestions.map(s => (
              <button
                key={s.label}
                onClick={() => setProjectName(s.label)}
                style={{
                  display: 'flex', alignItems: 'center', gap: '6px',
                  padding: '6px 12px', borderRadius: '6px',
                  background: isDark ? '#2A2A2A' : '#F5F5F5',
                  border: 'none', color: c.text, fontSize: '13px', fontWeight: 500,
                  cursor: 'pointer'
                }}
              >
                <span>{s.emoji}</span>
                <span>{s.label}</span>
              </button>
            ))}
          </div>
        </div>

        <div style={{ height: '1px', background: c.border, margin: '8px 0' }} />

        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
          <button onClick={onClose} style={{
            padding: '8px 16px', borderRadius: '6px', border: `1px solid ${c.border}`,
            background: 'transparent', color: c.text, fontSize: '14px', fontWeight: 500, cursor: 'pointer'
          }}>Cancel</button>
          <button
            disabled={!projectName.trim()}
            onClick={() => {
              onCreate(projectName.trim());
              onClose();
            }}
            style={{
              padding: '8px 16px', borderRadius: '6px', border: 'none',
              background: projectName.trim() ? (isDark ? '#FFF' : '#121212') : (isDark ? '#333' : '#E5E5E5'),
              color: projectName.trim() ? (isDark ? '#121212' : '#FFF') : (isDark ? '#666' : '#999'),
              fontSize: '14px', fontWeight: 500, cursor: projectName.trim() ? 'pointer' : 'not-allowed',
              opacity: projectName.trim() ? 1 : 0.5,
            }}
          >Create</button>
        </div>
      </div>
    </>
  );
}

// ─── Main Component ───────────────────────────────────────────────────────────
// ─── CodeBlock Component ────────────────────────────────────────────────────────

const CodeBlock = ({ inline, className, children, ...props }: any) => {
  const match = /language-(\w+)/.exec(className || '');
  const language = match ? match[1] : '';
  const [copied, setCopied] = useState(false);

  const handleCopy = () => {
    navigator.clipboard.writeText(String(children).replace(/\n$/, ''));
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  if (!inline) {
    const isDarkContext = true; // or inherit from a provider, but we'll use a premium dark theme for code blocks by default
    return (
      <div style={{
        margin: '24px auto',
        borderRadius: '12px',
        overflow: 'hidden',
        background: '#1E1E1E',
        border: '1px solid #333',
        maxWidth: '100%',
        width: '100%',
        boxShadow: '0 8px 24px rgba(0,0,0,0.15)'
      }}>
        <div style={{
          display: 'flex', justifyContent: 'space-between', alignItems: 'center',
          background: '#2A2A2A', padding: '10px 16px', borderBottom: '1px solid #333'
        }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <div style={{ display: 'flex', gap: '6px' }}>
              <div style={{ width: '12px', height: '12px', borderRadius: '50%', background: '#FF5F56' }} />
              <div style={{ width: '12px', height: '12px', borderRadius: '50%', background: '#FFBD2E' }} />
              <div style={{ width: '12px', height: '12px', borderRadius: '50%', background: '#27C93F' }} />
            </div>
            <span style={{ color: '#A0A0A0', fontSize: '13px', fontFamily: 'monospace', marginLeft: '8px' }}>{language || 'text'}</span>
          </div>
          <button
            onClick={handleCopy}
            style={{
              background: 'transparent', border: 'none', color: '#A0A0A0',
              display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', cursor: 'pointer',
              padding: '4px 8px', borderRadius: '6px', transition: 'background 0.2s'
            }}
            onMouseEnter={e => e.currentTarget.style.background = '#333'}
            onMouseLeave={e => e.currentTarget.style.background = 'transparent'}
          >
            {copied ? <CheckIcon /> : <CopyIcon />}
            {copied ? 'Copied!' : 'Copy code'}
          </button>
        </div>
        <div style={{ padding: '0', fontSize: '14px', margin: 0 }}>
          <SyntaxHighlighter
            style={vscDarkPlus as any}
            language={language}
            PreTag="div"
            customStyle={{ margin: 0, background: 'transparent', padding: '16px 20px', maxWidth: '100%', overflowX: 'auto', fontSize: '13px', lineHeight: '1.5' }}
            {...props}
          >
            {String(children).replace(/\n$/, '')}
          </SyntaxHighlighter>
        </div>
      </div>
    );
  }

  return (
    <code className={className} style={{ background: 'rgba(128,128,128,0.2)', padding: '2px 6px', borderRadius: '4px', fontSize: '0.9em' }} {...props}>
      {children}
    </code>
  );
};

function ChatOptionsDropdown({ chat, isDark, onClose, onPin, onRename, onDelete, style }: {
  chat: ChatSession;
  isDark: boolean;
  onClose: () => void;
  onPin: (chat: ChatSession) => void;
  onRename: (chat: ChatSession) => void;
  onDelete: (chat: ChatSession) => void;
  style: React.CSSProperties;
}) {
  const c = isDark ? colors.dark : colors.light;
  const btnStyle = {
    display: 'flex', alignItems: 'center', gap: '12px',
    width: '100%', padding: '10px 16px',
    background: 'transparent', border: 'none',
    color: c.text, fontSize: '14px', fontWeight: 400,
    cursor: 'pointer', textAlign: 'left' as const,
  };

  return (
    <>
      <div onClick={(e) => { e.stopPropagation(); onClose(); }} style={{ position: 'fixed', inset: 0, zIndex: 1200 }} />
      <div style={{
        position: 'fixed',
        background: isDark ? '#2A2A2A' : '#FFFFFF',
        borderRadius: '12px',
        border: `1px solid ${c.border}`,
        boxShadow: '0 10px 30px rgba(0,0,0,0.3)',
        zIndex: 1201,
        padding: '6px 0',
        minWidth: '220px',
        animation: 'fadeIn 0.15s ease-out',
        ...style
      }} onClick={e => e.stopPropagation()}>
        <button onClick={() => { onRename(chat); onClose(); }} style={btnStyle} onMouseEnter={e => e.currentTarget.style.background = c.surfaceHover} onMouseLeave={e => e.currentTarget.style.background = 'transparent'}><EditIcon /> Rename</button>
        <button onClick={() => { onPin(chat); onClose(); }} style={btnStyle} onMouseEnter={e => e.currentTarget.style.background = c.surfaceHover} onMouseLeave={e => e.currentTarget.style.background = 'transparent'}><PinIcon /> {chat.isPinned ? 'Unpin chat' : 'Pin chat'}</button>
        <div style={{ height: '1px', background: c.border, margin: '4px 0' }} />
        <button onClick={() => { onDelete(chat); onClose(); }} style={{ ...btnStyle, color: '#F87171' }} onMouseEnter={e => e.currentTarget.style.background = c.surfaceHover} onMouseLeave={e => e.currentTarget.style.background = 'transparent'}><TrashIcon /> Delete</button>
      </div>
    </>
  );
}

interface DocumentItem {
  id: string;
  name: string;
  status: string;
  size: string;
  date: string;
  file_type?: string;
}

interface MemoryStats {
  conversationItems: number;
  userPreferences: number;
  projectMemory: number;
  knowledgeMemory: number;
  storageMB: number;
}

interface SystemStats {
  activeModel: string;
  modelStatus: string;
  cpuUsage: string;
  ramUsage: string;
  gpuType: string;
  temperature: string;
  documents: number;
  embeddings: number;
  memoryItems: number;
  totalMemory: number;
  ramUsageBytes?: number;
  cpuUsageNum?: number;
  temperatureNum?: number | null;
  storageTotal: number;
  storageUsed: number;
  storageAvailable: number;
  storageName: string;
  storageMount: string;
  isUsbDrive: boolean;
}

interface DiagnosticsStats {
  backend: string;
  runtime: string;
  model: string;
  memory: string;
  gpu: string;
  embeddingEngine: string;
  retriever: string;
  promptPipeline: string;
}

export function ChatWorkspace() {
  const [projects, setProjects] = useState<Project[]>([]);
  const [chatSessions, setChatSessions] = useState<ChatSession[]>([]);
  const [documents, setDocuments] = useState<DocumentItem[]>([]);
  const [memoryStats, setMemoryStats] = useState<MemoryStats | null>(null);
  const [systemStats, setSystemStats] = useState<SystemStats | null>(null);
  const [diagnosticsStats, setDiagnosticsStats] = useState<DiagnosticsStats | null>(null);

  const [userName, setUserName] = useState('User');
  const [isSecurityModalOpen, setIsSecurityModalOpen] = useState(false);
  const [isPrivacyModalOpen, setIsPrivacyModalOpen] = useState(false);
  const [isHelpModalOpen, setIsHelpModalOpen] = useState(false);
  const [isClearDataModalOpen, setIsClearDataModalOpen] = useState(false);
  const [clearChats, setClearChats] = useState(false);
  const [clearDocs, setClearDocs] = useState(false);
  const [clearMemory, setClearMemory] = useState(false);
  const [isClearingData, setIsClearingData] = useState(false);

  useEffect(() => {
    fetch('/api/settings/username')
      .then(res => res.json())
      .then(data => {
        if (data && data.success && data.data) {
          const name = data.data.trim();
          if (name === 'USER' || name === '') {
            setUserName('User');
            fetch('/api/settings/username', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ value: 'User' })
            }).catch(err => console.error('Failed to save default username:', err));
          } else {
            setUserName(name);
          }
        } else {
          setUserName('User');
        }
      })
      .catch(err => {
        console.error('Failed to fetch username:', err);
        setUserName('User');
      });
  }, []);

  const handleSetUserName = (newName: string) => {
    setUserName(newName);
    fetch('/api/settings/username', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ value: newName }),
    }).catch(err => console.error('Failed to save username:', err));
  };

  useEffect(() => {
    const fetchStats = () => {
      fetch('/api/diagnostics')
        .then(res => res.json())
        .then(data => {
          if (data && data.success && data.data) {
            setDiagnosticsStats(data.data);
          }
        })
        .catch(err => console.error('Failed to fetch diagnostics:', err));

      fetch('/api/system/stats')
        .then(res => res.json())
        .then(data => {
          if (data && data.success && data.data) {
            const backendStats = data.data;
            setSystemStats({
              activeModel: backendStats.active_model || 'None',
              modelStatus: backendStats.model_status
                || (backendStats.active_model ? 'Active' : (backendStats.models_installed > 0 ? 'Loading' : 'NoModel')),
              cpuUsage: `${backendStats.cpu_usage.toFixed(1)}%`,
              ramUsage: `${(backendStats.ram_usage / (1024 * 1024 * 1024)).toFixed(1)} GB`,
              gpuType: backendStats.gpu_type || 'Unknown',
              temperature: backendStats.temperature_c ? `${backendStats.temperature_c}°C` : 'N/A',
              documents: backendStats.document_count || 0,
              embeddings: backendStats.embedding_count || 0,
              memoryItems: (backendStats.conversation_message_count || 0) + (backendStats.user_preference_count || 0),
              totalMemory: backendStats.total_memory || 8589934592, // default 8GB
              ramUsageBytes: backendStats.ram_usage || 0,
              cpuUsageNum: backendStats.cpu_usage || 0,
              temperatureNum: backendStats.temperature_c !== undefined && backendStats.temperature_c !== null ? backendStats.temperature_c : null,
              storageTotal: backendStats.storage_total || 0,
              storageUsed: backendStats.storage_used || 0,
              storageAvailable: backendStats.storage_available || 0,
              storageName: backendStats.storage_name || 'Unknown',
              storageMount: backendStats.storage_mount || 'Unknown',
              isUsbDrive: backendStats.is_usb_drive || false,
            });
          }
        })
        .catch(err => console.error('Failed to fetch system stats:', err));
    };

    const loadDocuments = () => {
      fetchDocumentsList()
        .then(setDocuments)
        .catch(err => console.error('Failed to fetch documents:', err));
    };

    fetchStats();
    loadDocuments();
    const intervalId = setInterval(() => {
      fetchStats();
      loadDocuments();
    }, 5000);
    return () => clearInterval(intervalId);
  }, []);

  const handleClearData = async () => {
    setIsClearingData(true);
    try {
      const res = await fetch('/api/system/clear', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ chats: clearChats, documents: clearDocs, memory: clearMemory })
      });
      const data = await res.json();
      if (!res.ok || !data.success) {
        throw new Error(data.error || 'Failed to clear data');
      }

      // Clear states
      if (clearChats) {
        setChatSessions([]);
        setActiveChatId(null);
      }
      if (clearDocs) {
        setDocuments([]);
      }

      // Reset checkboxes
      setClearChats(false);
      setClearDocs(false);
      setClearMemory(false);

      setIsClearDataModalOpen(false);

      // Reload page to start fresh
      window.location.reload();
    } catch (e: any) {
      console.error(e);
      setErrorMessage(e.message || 'Failed to clear data');
    } finally {
      setIsClearingData(false);
    }
  };
  // Parse initial chat ID from URL (e.g., /chat/c1234567890)
  const getInitialChatId = (): string | null => {
    if (typeof window !== 'undefined') {
      const match = window.location.pathname.match(/^\/chat\/(.+)$/);
      if (match) return decodeURIComponent(match[1]);
    }
    return null;
  };
  const [activeChatId, setActiveChatIdRaw] = useState<string | null>(getInitialChatId());

  // Wrapper that also updates URL when chat ID changes
  const setActiveChatId = (id: string | null) => {
    setActiveChatIdRaw(id);
    if (typeof window !== 'undefined') {
      const path = id ? `/chat/${encodeURIComponent(id)}` : '/';
      if (window.location.pathname !== path) {
        window.history.pushState({ view: 'chat', chatId: id }, '', path);
      }
    }
  };
  const [menuOpenChatId, setMenuOpenChatId] = useState<string | null>(null);
  const [menuCoords, setMenuCoords] = useState<{ top: number, left: number } | null>(null);
  const [hoveredChatId, setHoveredChatId] = useState<string | null>(null);

  const [chatToDelete, setChatToDelete] = useState<ChatSession | null>(null);
  const [editingChatId, setEditingChatId] = useState<string | null>(null);
  const [editingChatName, setEditingChatName] = useState("");

  const [isDragging, setIsDragging] = useState(false);

  const pinnedChats = chatSessions.filter(c => c.isPinned);
  const recentChats = chatSessions.filter(c => !c.isPinned);

  const togglePin = (chat: ChatSession, e?: React.MouseEvent) => {
    e?.stopPropagation();
    const updatedChat = { ...chat, isPinned: !chat.isPinned };
    setChatSessions(prev => prev.map(c => c.id === chat.id ? updatedChat : c));
    fetch('/api/chats', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(serializeChatForApi(updatedChat)) }).catch(err => console.error('Failed to sync chat:', err));
  };

  const renameChat = (chat: ChatSession) => {
    setEditingChatId(chat.id);
    setEditingChatName(chat.name);
  };

  const handleRenameSubmit = (chat: ChatSession) => {
    if (editingChatName && editingChatName.trim() && editingChatName.trim() !== chat.name) {
      const updatedChat = { ...chat, name: editingChatName.trim() };
      setChatSessions(prev => prev.map(c => c.id === chat.id ? updatedChat : c));
      fetch('/api/chats', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(serializeChatForApi(updatedChat)) }).catch(err => console.error('Failed to sync chat:', err));
    }
    setEditingChatId(null);
  };

  const deleteChat = (chat: ChatSession) => {
    setChatToDelete(chat);
  };

  const confirmDelete = () => {
    if (chatToDelete) {
      fetch(`/api/chats/${chatToDelete.id}`, { method: 'DELETE' }).catch(err => console.error('Failed to delete chat:', err));
      setChatSessions(prev => prev.filter(c => c.id !== chatToDelete.id));
      if (activeChatId === chatToDelete.id) {
        setActiveChatId(null);
      }
      setChatToDelete(null);
    }
  };

  const [documentToDelete, setDocumentToDelete] = useState<DocumentItem | null>(null);

  const confirmDeleteDocument = async () => {
    if (!documentToDelete) return;
    try {
      const res = await fetch(`/embedding/document/${documentToDelete.id}`, { method: 'DELETE' });
      if (!res.ok) throw new Error('Delete failed');
      const docs = await fetchDocumentsList();
      setDocuments(docs);
    } catch (e) {
      console.error('Failed to delete document:', e);
      alert('Failed to delete document.');
    } finally {
      setDocumentToDelete(null);
    }
  };

  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const getInitialTheme = (): ThemeMode => {
    if (typeof window !== 'undefined') {
      const savedTheme = window.localStorage.getItem('theme');
      if (savedTheme === 'dark' || savedTheme === 'light' || savedTheme === 'system') {
        return savedTheme as ThemeMode;
      }
    }
    return 'system';
  };
  const getInitialView = (): ViewType => {
    if (typeof window !== 'undefined') {
      const pathname = window.location.pathname;
      // /chat or /chat/{id} both map to 'chat' view
      if (pathname === '/' || pathname.startsWith('/chat')) return 'chat';
      const path = pathname.replace('/', '');
      const validViews: ViewType[] = ['documents', 'models', 'tools', 'security', 'privacy', 'help'];
      if (validViews.includes(path as ViewType)) {
        return path as ViewType;
      }
    }
    return 'chat';
  };
  const [activeView, setActiveView] = useState<ViewType>(getInitialView());
  const [activeModel, setActiveModel] = useState<string>('Fast');
  const [loadingModel, setLoadingModel] = useState<string | null>(null);
  const [availableModels, setAvailableModels] = useState<string[]>([]);
  const [showModelDropdown, setShowModelDropdown] = useState(false);
  const [hasError, setHasError] = useState(false);

  // Guard: prevents 5-second system stats polling from overwriting activeModel during a switch
  const isSwitchingModelRef = useRef(false);

  const activeChat = chatSessions.find(c => c.id === activeChatId);
  const messages = activeChat?.messages || [];

  const [input, setInput] = useState('');
  const [isTyping, setIsTyping] = useState(false);
  const [isThinking, setIsThinking] = useState(false);
  const [attachment, setAttachment] = useState<File | null>(null);
  const [attachmentStatus, setAttachmentStatus] = useState<AttachmentStatus>('idle');
  const [attachmentContext, setAttachmentContext] = useState<string | null>(null);
  const [attachmentError, setAttachmentError] = useState<string | null>(null);
  const [isListening, setIsListening] = useState(false);
  const [recognitionRef, setRecognitionRef] = useState<any>(null);
  const abortControllerRef = useRef<AbortController | null>(null);
  const [showUserMenu, setShowUserMenu] = useState(false);
  const [showSearch, setShowSearch] = useState(false);
  const [showNewProject, setShowNewProject] = useState(false);
  const getInitialSidebarState = () => {
    if (typeof window !== 'undefined') {
      const saved = window.localStorage.getItem('isSidebarPinned');
      if (saved !== null) return saved === 'true';
    }
    return false;
  };

  useEffect(() => {
    if (typeof window !== 'undefined') {
      let path: string;
      if (activeView === 'chat') {
        // Include chat ID in URL when viewing a specific chat
        path = activeChatId ? `/chat/${encodeURIComponent(activeChatId)}` : '/';
      } else {
        path = `/${activeView}`;
      }
      if (window.location.pathname !== path) {
        window.history.pushState({ view: activeView, chatId: activeChatId }, '', path);
      }
    }
  }, [activeView, activeChatId]);

  useEffect(() => {
    const handlePopState = (event: PopStateEvent) => {
      const pathname = window.location.pathname;
      // Check for /chat/{id} pattern
      const chatMatch = pathname.match(/^\/chat\/(.+)$/);
      if (chatMatch) {
        setActiveChatIdRaw(decodeURIComponent(chatMatch[1]));
        setActiveView('chat');
        return;
      }
      if (pathname === '/' || pathname === '/chat') {
        setActiveChatIdRaw(null);
        setActiveView('chat');
        return;
      }
      const path = pathname.replace('/', '');
      const validViews: ViewType[] = ['documents', 'models', 'tools', 'security', 'privacy', 'help'];
      if (validViews.includes(path as ViewType)) {
        setActiveView(path as ViewType);
      } else {
        setActiveView('chat');
      }
    };
    window.addEventListener('popstate', handlePopState);
    return () => window.removeEventListener('popstate', handlePopState);
  }, []);
  const [isSidebarPinned, setIsSidebarPinned] = useState(getInitialSidebarState);

  useEffect(() => {
    window.localStorage.setItem('isSidebarPinned', isSidebarPinned.toString());
  }, [isSidebarPinned]);

  const messagesEndRef = useRef<HTMLDivElement>(null);
  const { theme, setTheme, resolvedTheme } = useTheme();
  const isDark = resolvedTheme === 'dark';
  const themeColors = isDark ? colors.dark : colors.light;

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, isTyping, isThinking]);

  const currentModelName = systemStats?.activeModel || activeModel;
  const visionSupported = isVisionModel(currentModelName);

  // Remove image attachment if user switches to a non-vision model
  useEffect(() => {
    if (attachment?.type.startsWith('image/') && !visionSupported) {
      clearAttachment();
    }
  }, [currentModelName, visionSupported]);

  const switchModel = async (modelName: string) => {
    // Block the system stats polling from overwriting activeModel during the switch
    isSwitchingModelRef.current = true;
    setActiveModel('Loading...');
    try {
      const response = await fetch('/api/models/load', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ model_id: modelName }),
      });
      const json = await response.json();
      if (json.success) {
        setActiveModel(modelName);
      } else {
        setActiveModel(systemStats?.activeModel || modelName);
      }
    } catch {
      setActiveModel(systemStats?.activeModel || 'Error');
    } finally {
      // Re-enable sync after a short delay to let the system stats catch up
      setTimeout(() => { isSwitchingModelRef.current = false; }, 2000);
    }
  };

  const refreshModels = async () => {
    try {
      const modelsRes = await fetch('/api/models');
      if (modelsRes.ok) {
        const response = await modelsRes.json();
        if (response.success && response.data) {
          setAvailableModels(response.data.map((model: { name: string }) => model.name));
        }
      }
    } catch (err) {
      console.error('Failed to fetch models:', err);
    }
  };

  useEffect(() => {
    // Don't overwrite activeModel if we're in the middle of switching models
    if (isSwitchingModelRef.current) return;
    if (systemStats?.activeModel && systemStats.activeModel !== 'None') {
      setActiveModel(systemStats.activeModel);
    }
  }, [systemStats?.activeModel]);

  useEffect(() => {
    if (systemStats?.modelStatus === 'NoModel') {
      const seen = localStorage.getItem('rigel_models_prompt');
      if (!seen) {
        localStorage.setItem('rigel_models_prompt', '1');
        setActiveView('models');
      }
    }
  }, [systemStats?.modelStatus]);

  useEffect(() => {
    refreshModels();

    // Fetch chat history and restore active chat from URL
    const fetchChats = async () => {
      try {
        const chatsRes = await fetch('/api/chats');
        if (chatsRes.ok) {
          const response = await chatsRes.json();
          if (response.success && response.data) {
            const loadedSessions = response.data.map((session: ChatSession) => ({
              ...session,
              messages: (session.messages || []).map((m: { id: string; role: string; content: unknown }) =>
                normalizeMessageFromDb(m)
              ),
            }));
            setChatSessions(loadedSessions);

            // Restore active chat from URL if it exists in loaded sessions
            const urlChatId = getInitialChatId();
            if (urlChatId && loadedSessions.some((s: ChatSession) => s.id === urlChatId)) {
              setActiveChatIdRaw(urlChatId);
            }
          }
        }
      } catch (err) {
        console.error('Failed to fetch chats:', err);
      }
    };
    fetchChats();
  }, []);

  const createNewChat = () => {
    setActiveChatId(null);
    setActiveView('chat');
    clearAttachment();
    // Push clean URL for new chat
    if (typeof window !== 'undefined' && window.location.pathname !== '/') {
      window.history.pushState({ view: 'chat', chatId: null }, '', '/');
    }
  };
  const handleStop = () => {
    if (abortControllerRef.current) {
      abortControllerRef.current.abort();
      abortControllerRef.current = null;
      setIsTyping(false);
      setIsThinking(false);
    }
  };

  const handleDocumentsUpload = () => {
    const fileInput = document.createElement('input');
    fileInput.type = 'file';
    fileInput.accept = 'image/*,application/pdf,.txt,.md,.xlsx,.xls';
    fileInput.onchange = async () => {
      if (!fileInput.files?.[0]) return;
      const file = fileInput.files[0];
      const formData = new FormData();
      formData.append('file', file);
      try {
        const isImage = file.type.startsWith('image/');
        const endpoint = isImage ? '/embedding/register' : '/embedding/upload';
        const res = await fetch(endpoint, { method: 'POST', body: formData });
        if (!res.ok) throw new Error('Upload failed');
        if (!isImage) {
          const data = await res.json();
          if (data.id) await pollDocumentReady(data.id);
        }
        const docs = await fetchDocumentsList();
        setDocuments(docs);
      } catch (e) {
        console.error('Document upload failed:', e);
        setErrorMessage('Failed to upload document. Please try again.');
      }
    };
    fileInput.click();
  };


  const clearAttachment = () => {
    setAttachment(null);
    setAttachmentContext(null);
    setAttachmentStatus('idle');
    setAttachmentError(null);
  };

  const processAttachmentFile = async (file: File) => {
    if (file.size > 5 * 1024 * 1024) {
      setErrorMessage('File size exceeds the 5MB limit.');
      return;
    }

    const modelName = systemStats?.activeModel || activeModel;
    if (file.type.startsWith('image/') && !isVisionModel(modelName)) {
      setErrorMessage('Image upload requires a vision-capable model (e.g. LLaVA, Qwen-VL). Switch to a vision model in the model selector, or upload a PDF/document instead.');
      return;
    }

    setAttachment(file);
    setAttachmentStatus('uploading');
    setAttachmentContext(null);
    setAttachmentError(null);

    try {
      if (file.type.startsWith('image/')) {
        // Images require a vision-capable model — validated above
        const reader = new FileReader();
        const base64 = await new Promise<string>((resolve, reject) => {
          reader.onload = () => resolve(reader.result as string);
          reader.onerror = () => reject(new Error('Failed to read image'));
          reader.readAsDataURL(file);
        });
        const thumbnail = await createImageThumbnail(file);
        setAttachmentContext(JSON.stringify([
          { type: 'image_url', image_url: { url: base64 } },
          { _thumbnail: thumbnail, _name: file.name },
        ]));
        const formData = new FormData();
        formData.append('file', file);
        fetch('/embedding/register', { method: 'POST', body: formData })
          .then(() => fetchDocumentsList().then(setDocuments))
          .catch(err => console.error('Failed to register image:', err));
        setAttachmentStatus('ready');
      } else {
        const formData = new FormData();
        formData.append('file', file);
        const uploadRes = await fetch('/embedding/upload', { method: 'POST', body: formData });
        if (!uploadRes.ok) throw new Error('Upload failed');
        const uploadData = await uploadRes.json();
        const docId = uploadData.id;
        if (!docId) throw new Error(uploadData.error || 'No document ID returned');

        await pollDocumentReady(docId);

        const contentRes = await fetch(`/embedding/content/${docId}`);
        const contentData = await contentRes.json();
        if (!contentData.success || !contentData.text?.trim()) {
          throw new Error(contentData.error || 'Could not extract text from document');
        }

        const preview = contentData.text.length > 12000
          ? contentData.text.slice(0, 12000) + '…'
          : contentData.text;

        setAttachmentContext(
          `[DOCUMENT CONTEXT: doc_id=${docId} filename="${file.name}"]\n${preview}`
        );
        setAttachmentStatus('ready');
        fetchDocumentsList().then(setDocuments).catch(err => console.error('Failed to refresh documents:', err));
      }
    } catch (e: any) {
      console.error('Upload failed', e);
      setAttachmentStatus('error');
      setAttachmentError(e.message || 'Processing failed');
      setAttachmentContext(null);
    }
  };

  const handleSend = async () => {
    // Stop listening if active
    if (isListening && recognitionRef) {
      recognitionRef.stop();
      setIsListening(false);
      setRecognitionRef(null);
    }

    let displayText = input.trim();
    const messageAttachments: MessageAttachment[] = [];
    let llmContext: string | undefined;

    if (attachment && attachmentContext) {
      if (attachmentContext.startsWith('[{') || attachmentContext.startsWith('{')) {
        const parsed = JSON.parse(attachmentContext);
        if (Array.isArray(parsed)) {
          const thumbMeta = parsed.find((p: any) => p._thumbnail);
          messageAttachments.push({
            type: 'image',
            name: thumbMeta?._name || attachment.name,
            previewUrl: thumbMeta?._thumbnail,
          });
          llmContext = undefined; // multimodal — content sent as parts below
        } else if (parsed.llm) {
          messageAttachments.push({
            type: 'image',
            name: parsed.name || attachment.name,
            previewUrl: parsed.thumbnail,
          });
          llmContext = parsed.llm;
        }
      } else if (attachment.type.startsWith('image/')) {
        const thumbnail = await createImageThumbnail(attachment).catch(() => undefined);
        messageAttachments.push({
          type: 'image',
          name: attachment.name,
          previewUrl: thumbnail,
        });
        llmContext = attachmentContext;
      } else {
        messageAttachments.push({
          type: 'pdf',
          name: attachment.name,
          docId: extractDocId(attachmentContext),
        });
        llmContext = attachmentContext;
      }
    }

    if (attachment && attachmentStatus !== 'ready') return;
    if (!displayText && messageAttachments.length === 0) return;
    if (isTyping) return;

    const isNewAttachment = messageAttachments.length > 0;
    const isImageOnly = isNewAttachment && messageAttachments.some(a => a.type === 'image') && !displayText;

    const userId = 'u' + Date.now();
    const asstId = 'a' + (Date.now() + 1);

    let currentChatId = activeChatId;
    if (!currentChatId) {
      currentChatId = 'c' + Date.now();
      const chatName = displayText.substring(0, 30) || messageAttachments[0]?.name || 'New chat';
      const newChat: ChatSession = {
        id: currentChatId,
        projectId: null,
        name: chatName + (displayText.length > 30 ? '...' : ''),
        messages: [],
        updatedAt: Date.now(),
      };
      setChatSessions(prev => [newChat, ...prev]);
      setActiveChatId(currentChatId);
    }

    const newMessage: Message = {
      id: userId,
      role: 'user',
      content: displayText,
      attachments: messageAttachments.length ? messageAttachments : undefined,
      llmContext,
    };

    // Insert user message ONLY and sync
    setChatSessions(prev => {
      const newState = prev.map(c =>
        c.id === currentChatId ? {
          ...c,
          messages: [...c.messages, newMessage],
          updatedAt: Date.now()
        } : c
      );

      const updatedChat = newState.find(c => c.id === currentChatId);
      if (updatedChat) {
        const payload = serializeChatForApi(updatedChat);
        fetch('/api/chats', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload) }).catch(err => console.error('Failed to sync chat:', err));
      }

      return newState;
    });

    const savedAttachmentContext = attachmentContext;

    setInput('');
    clearAttachment();
    setIsTyping(true);
    setIsThinking(true);

    const priorMessages = chatSessions.find(c => c.id === currentChatId)?.messages ?? [];
    const scopedHistory = buildScopedApiHistory(priorMessages, isNewAttachment);
    let assistantContent = '';

    // Build multimodal API content if vision model path
    const apiNewMessage = (() => {
      if (savedAttachmentContext?.startsWith('[{')) {
        const parts = JSON.parse(savedAttachmentContext).filter((p: any) => !p._thumbnail && !p._name);
        const text = isImageOnly
          ? IMAGE_DESCRIBE_PROMPT
          : (displayText || 'Describe this image.');
        return {
          role: 'user' as const,
          content: [
            { type: 'text', text },
            ...parts,
          ],
        };
      }

      if (isImageOnly && llmContext) {
        return {
          role: 'user' as const,
          content: `${IMAGE_DESCRIBE_PROMPT}\n\n${llmContext}`,
        };
      }

      return { role: 'user' as const, content: buildApiMessageContent(newMessage, true) };
    })();

    const systemPrompt = isImageOnly
      ? `${CHAT_SYSTEM_PROMPT}\n\n${IMAGE_DESCRIBE_PROMPT}`
      : CHAT_SYSTEM_PROMPT;

    try {
      abortControllerRef.current = new AbortController();
      const response = await fetch('/api/chat', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          messages: [
            { role: 'system', content: systemPrompt },
            ...scopedHistory,
            apiNewMessage,
          ],
          stream: true,
          sessionId: currentChatId,
        }),
        signal: abortControllerRef.current.signal
      });

      if (!response.ok) throw new Error('API Error');
      if (!response.body) throw new Error('No response body');

      const reader = response.body.getReader();
      const decoder = new TextDecoder('utf-8');

      let done = false;
      while (!done) {
        const { value, done: readerDone } = await reader.read();
        done = readerDone;
        if (value) {
          const chunk = decoder.decode(value, { stream: true });
          const lines = chunk.split('\n');
          for (const line of lines) {
            if (line.startsWith('data: ')) {
              const dataStr = line.slice(6).trim();
              if (dataStr === '[DONE]') continue;
              if (!dataStr) continue;

              try {
                const data = JSON.parse(dataStr);
                if (data.choices && data.choices[0] && data.choices[0].delta && data.choices[0].delta.content) {
                  const contentChunk = data.choices[0].delta.content;
                  assistantContent += contentChunk;
                  setIsThinking(false);
                  setChatSessions(prev => prev.map(c => {
                    if (c.id !== currentChatId) return c;
                    const msgs = [...c.messages];
                    const asstMsgIndex = msgs.findIndex(m => m.id === asstId);
                    if (asstMsgIndex !== -1) {
                      msgs[asstMsgIndex] = { ...msgs[asstMsgIndex], content: msgs[asstMsgIndex].content + contentChunk };
                    } else {
                      msgs.push({ id: asstId, role: 'assistant', content: contentChunk });
                    }
                    return { ...c, messages: msgs, updatedAt: Date.now() };
                  }));
                }
              } catch (e) {
                // Ignore parse errors on incomplete chunks
              }
            }
          }
        }
      }
    } catch (err: any) {
      if (err.name === 'AbortError') {
        console.log('Generation stopped by user');
      } else {
        console.error('Chat error:', err);
        setHasError(true);
        setTimeout(() => setHasError(false), 3000);
      }
    } finally {
      setIsTyping(false);
      setIsThinking(false);
      abortControllerRef.current = null;

      // Sync final state
      setChatSessions(prev => {
        const updatedChat = prev.find(c => c.id === currentChatId);
        if (updatedChat) {
          fetch('/api/chats', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(serializeChatForApi(updatedChat)) }).catch(err => console.error('Failed to sync chat:', err));
        }
        return prev;
      });
    }
  };

  const handleAttachment = () => {
    const modelName = systemStats?.activeModel || activeModel;
    const allowsImages = isVisionModel(modelName);

    const fileInput = document.createElement('input');
    fileInput.type = 'file';
    fileInput.accept = allowsImages
      ? 'image/*,application/pdf,.txt,.md,.xlsx,.xls'
      : 'application/pdf,.txt,.md,.xlsx,.xls';
    fileInput.onchange = async () => {
      if (fileInput.files && fileInput.files[0]) {
        await processAttachmentFile(fileInput.files[0]);
      }
    };
    fileInput.click();
  };

  const handleMicClick = () => {
    if (isTyping) return;

    // If already listening, stop it
    if (isListening && recognitionRef) {
      recognitionRef.stop();
      setIsListening(false);
      setRecognitionRef(null);
      return;
    }

    const SpeechRecognition = (window as any).SpeechRecognition || (window as any).webkitSpeechRecognition;
    if (!SpeechRecognition) {
      setErrorMessage("Your browser does not support Speech Recognition.");
      return;
    }

    const recognition = new SpeechRecognition();
    recognition.continuous = true;
    recognition.interimResults = true;
    recognition.lang = 'en-US';

    recognition.onstart = () => setIsListening(true);

    recognition.onresult = (event: any) => {
      let interimTranscript = '';
      let finalTranscript = '';
      for (let i = event.resultIndex; i < event.results.length; ++i) {
        if (event.results[i].isFinal) {
          finalTranscript += event.results[i][0].transcript;
        } else {
          interimTranscript += event.results[i][0].transcript;
        }
      }
      if (finalTranscript) {
        setInput(prev => prev + (prev && !prev.endsWith(' ') ? ' ' : '') + finalTranscript);
      }
    };

    recognition.onerror = (event: any) => {
      console.error(event.error);
      setIsListening(false);
      setRecognitionRef(null);
    };
    recognition.onend = () => {
      // Don't auto-stop - only stop if we manually called it
      // But some browsers stop automatically, so we need to handle that
      if (isListening) {
        try {
          recognition.start();
        } catch (e) {
          // If start fails, just stop
          setIsListening(false);
          setRecognitionRef(null);
        }
      }
    };

    setRecognitionRef(recognition);
    recognition.start();
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  };

  const hasMessages = messages.length > 0;
  const SIDEBAR_W = 64;

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    // Only set false if leaving the main container
    if (e.currentTarget === e.target) {
      setIsDragging(false);
    }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);

    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      processAttachmentFile(e.dataTransfer.files[0]);
    }
  };

  const attachmentReady = !attachment || attachmentStatus === 'ready';
  const canSend = !isTyping && attachmentReady && (input.trim().length > 0 || (attachment && attachmentStatus === 'ready'));

  return (
    <div
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      style={{
        display: 'flex', height: '100vh', width: '100%',
        background: themeColors.background,
        fontFamily: 'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif',
        color: themeColors.text,
        overflow: 'hidden',
        position: 'relative'
      }}>
      <AnimatePresence>
        {isDragging && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            style={{
              position: 'absolute',
              top: 0, left: 0, right: 0, bottom: 0,
              background: isDark ? 'rgba(0,0,0,0.6)' : 'rgba(255,255,255,0.6)',
              backdropFilter: 'blur(8px)',
              zIndex: 9999,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'center',
              border: `2px dashed ${themeColors.primary}`,
              margin: '12px',
              borderRadius: '24px'
            }}
          >
            <div style={{
              background: themeColors.sidebar,
              padding: '24px 48px',
              borderRadius: '16px',
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              boxShadow: '0 10px 40px rgba(0,0,0,0.2)'
            }}>
              <PlusCircleIcon />
              <h2 style={{ marginTop: '16px', fontWeight: 600 }}>Drop files here</h2>
              <p style={{ color: themeColors.muted, marginTop: '8px' }}>Attach images, PDFs, or documents</p>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* ════ LEFT SIDEBAR ════════════════════════════════════════════════════ */}
      <aside
        style={{
          width: isSidebarPinned ? '260px' : SIDEBAR_W + 'px', flexShrink: 0,
          position: 'relative', overflow: 'hidden',
          display: 'flex', flexDirection: 'column',
          background: themeColors.sidebar,
          borderRight: '1px solid ' + (isDark ? '#222' : '#F4F4F4'),
          zIndex: 50,
          transition: 'width 0.2s cubic-bezier(0.4, 0, 0.2, 1)',
        }}
      >
        {/* Slim Content */}
        <div style={{
          position: 'absolute', top: 0, left: 0, width: SIDEBAR_W + 'px', height: '100%',
          display: 'flex', flexDirection: 'column', alignItems: 'center', padding: '16px 0',
          opacity: isSidebarPinned ? 0 : 1,
          pointerEvents: isSidebarPinned ? 'none' : 'auto',
          transition: 'opacity 0.15s ease-out',
        }}>
          {/* Top Logo */}
          <div style={{ marginBottom: '24px', cursor: 'pointer' }} onClick={() => setIsSidebarPinned(true)}>
            <ProjectLogo size={28} isError={hasError} />
          </div>

          {/* Icons */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: '24px', alignItems: 'center' }}>
            <button onClick={() => createNewChat()} style={{
              background: 'none', border: 'none', padding: 0, cursor: 'pointer',
              color: activeView === 'chat' ? '#FF6B35' : themeColors.textSecondary, display: 'flex', alignItems: 'center', justifyContent: 'center'
            }} title="New Chat">
              <PlusCircleIcon />
            </button>
            <button onClick={() => setShowSearch(true)} style={{ background: 'none', border: 'none', padding: 0, display: 'flex', color: themeColors.textSecondary, cursor: 'pointer' }} title="Search">
              <SearchIcon />
            </button>
            <button onClick={() => setActiveView('documents')} style={{ background: 'none', border: 'none', padding: 0, display: 'flex', color: activeView === 'documents' ? '#FF6B35' : themeColors.textSecondary, cursor: 'pointer' }} title="Documents"><DocumentIcon /></button>
            <button onClick={() => setActiveView('models')} style={{ background: 'none', border: 'none', padding: 0, display: 'flex', color: activeView === 'models' ? '#FF6B35' : themeColors.textSecondary, cursor: 'pointer' }} title="Models"><CubeIcon /></button>
            <button onClick={() => setActiveView('tools')} style={{ background: 'none', border: 'none', padding: 0, display: 'flex', color: activeView === 'tools' ? '#FF6B35' : themeColors.textSecondary, cursor: 'pointer' }} title="Tools"><PlugIcon /></button>
          </div>
          <div style={{ flex: 1 }} />
          {/* Bottom Avatar */}
          <button
            onClick={() => setShowUserMenu(true)} title="Account / Settings"
            style={{
              width: '32px', height: '32px', borderRadius: '4px',
              background: isDark ? '#2A2A2A' : '#EBEBEB',
              display: 'flex', alignItems: 'center', justifyContent: 'center',
              fontSize: '11px', fontWeight: 600, color: themeColors.text,
              border: 'none', cursor: 'pointer', textTransform: 'uppercase', marginBottom: '8px'
            }}
          >{userName ? userName.slice(0, 2) : 'SS'}</button>
        </div>

        {/* Expanded Content */}
        <div style={{
          position: 'absolute', top: 0, left: 0, width: '260px', height: '100%',
          display: 'flex', flexDirection: 'column', padding: '16px',
          opacity: isSidebarPinned ? 1 : 0,
          pointerEvents: isSidebarPinned ? 'auto' : 'none',
          transition: 'opacity 0.2s ease-in 0.05s',
        }}>
          {/* Header */}
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: '12px', marginBottom: '20px', paddingLeft: '4px', paddingRight: '4px' }}>
            <button onClick={() => setIsSidebarPinned(false)} style={{ background: 'none', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', display: 'flex', alignItems: 'center' }}><SidebarToggleIcon /></button>
            <button onClick={() => setShowSearch(true)} style={{ background: 'none', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', display: 'flex', alignItems: 'center' }}><SearchIcon /></button>
          </div>



          {/* Actions */}
          <button style={{
            display: 'flex', alignItems: 'center', gap: '12px', width: '100%',
            padding: '8px 12px', background: (activeView === 'chat' && !activeChatId) ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none', borderRadius: '8px',
            color: (activeView === 'chat' && !activeChatId) ? themeColors.text : themeColors.textSecondary, fontSize: '14px', fontWeight: 500, cursor: 'pointer', marginBottom: '2px'
          }} onClick={() => createNewChat()}>
            <span style={{ color: activeView === 'chat' ? '#FF6B35' : themeColors.textSecondary, display: 'flex' }}><PlusCircleIcon /></span> New Chat
          </button>

          <button onClick={() => setActiveView('documents')} style={{
            display: 'flex', alignItems: 'center', gap: '12px', width: '100%',
            padding: '8px 12px', background: activeView === 'documents' ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none', borderRadius: '8px',
            color: activeView === 'documents' ? themeColors.text : themeColors.textSecondary, fontSize: '14px', fontWeight: 500, cursor: 'pointer', marginBottom: '2px'
          }}>
            <span style={{ color: activeView === 'documents' ? '#FF6B35' : themeColors.textSecondary, display: 'flex' }}><DocumentIcon /></span> Documents
          </button>

          <button onClick={() => setActiveView('models')} style={{
            display: 'flex', alignItems: 'center', gap: '12px', width: '100%',
            padding: '8px 12px', background: activeView === 'models' ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none', borderRadius: '8px',
            color: activeView === 'models' ? themeColors.text : themeColors.textSecondary, fontSize: '14px', fontWeight: 500, cursor: 'pointer', marginBottom: '2px'
          }}>
            <span style={{ color: activeView === 'models' ? '#FF6B35' : themeColors.textSecondary, display: 'flex' }}><CubeIcon /></span> Models
          </button>

          <button onClick={() => setActiveView('tools')} style={{
            display: 'flex', alignItems: 'center', gap: '12px', width: '100%',
            padding: '8px 12px', background: activeView === 'tools' ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none', borderRadius: '8px',
            color: activeView === 'tools' ? themeColors.text : themeColors.textSecondary, fontSize: '14px', fontWeight: 500, cursor: 'pointer', marginBottom: '2px'
          }}>
            <span style={{ color: activeView === 'tools' ? '#FF6B35' : themeColors.textSecondary, display: 'flex' }}><PlugIcon /></span> Tools
          </button>



          {/* Sections */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', overflowY: 'auto' }}>

            {/* Pinned Chats */}
            {pinnedChats.length > 0 && (
              <div style={{ marginBottom: '16px' }}>
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '4px 12px', marginBottom: '4px' }}>
                  <span style={{ fontSize: '11px', fontWeight: 600, color: themeColors.text, textTransform: 'uppercase', letterSpacing: '0.5px' }}>Pinned</span>
                </div>
                {pinnedChats.map(c => (
                  <div key={c.id} style={{ position: 'relative' }} onMouseEnter={() => setHoveredChatId(c.id)} onMouseLeave={() => setHoveredChatId(null)}>
                    <button onClick={() => { setActiveChatId(c.id); setActiveView('chat'); }} style={{
                      display: 'flex', alignItems: 'center', width: '100%',
                      padding: '8px 12px', background: activeChatId === c.id || menuOpenChatId === c.id ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none',
                      color: themeColors.text, fontSize: '14px', cursor: 'pointer', textAlign: 'left', borderRadius: '6px',
                      whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis'
                    }}>
                      {editingChatId === c.id ? (
                        <input
                          autoFocus
                          value={editingChatName}
                          onChange={e => setEditingChatName(e.target.value)}
                          onBlur={() => handleRenameSubmit(c)}
                          onKeyDown={e => {
                            if (e.key === 'Enter') handleRenameSubmit(c);
                            if (e.key === 'Escape') setEditingChatId(null);
                          }}
                          style={{
                            flex: 1, background: 'transparent', border: 'none', outline: 'none',
                            color: '#60A5FA', fontSize: '14px', width: '100%', padding: 0
                          }}
                        />
                      ) : (
                        <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis' }}>{c.name}</span>
                      )}
                    </button>
                    {(hoveredChatId === c.id || menuOpenChatId === c.id) && (
                      <div style={{ position: 'absolute', right: '4px', top: '50%', transform: 'translateY(-50%)', display: 'flex', gap: '4px', background: activeChatId === c.id || menuOpenChatId === c.id ? (isDark ? '#2A2A2A' : '#EBEBEB') : themeColors.sidebar, padding: '2px 0 2px 8px', borderRadius: '6px' }}>
                        <button onClick={(e) => togglePin(c, e)} style={{ background: 'transparent', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', padding: '4px', borderRadius: '4px', display: 'flex' }} onMouseEnter={e => e.currentTarget.style.color = themeColors.text} onMouseLeave={e => e.currentTarget.style.color = themeColors.textSecondary}><PinFilledIcon /></button>
                        <button onClick={(e) => { e.stopPropagation(); const rect = e.currentTarget.getBoundingClientRect(); const isNearBottom = window.innerHeight - rect.bottom < 150; setMenuCoords({ top: isNearBottom ? rect.top - 130 : rect.bottom + 4, left: rect.left }); setMenuOpenChatId(c.id); }} style={{ background: 'transparent', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', padding: '4px', borderRadius: '4px', display: 'flex' }} onMouseEnter={e => e.currentTarget.style.color = themeColors.text} onMouseLeave={e => e.currentTarget.style.color = themeColors.textSecondary}><MoreHorizontalIcon /></button>
                      </div>
                    )}
                    {menuOpenChatId === c.id && menuCoords && (
                      <ChatOptionsDropdown chat={c} isDark={isDark} onClose={() => setMenuOpenChatId(null)} onPin={(c) => togglePin(c, { stopPropagation: () => { } } as any)} onRename={renameChat} onDelete={deleteChat} style={{ top: menuCoords.top, left: menuCoords.left }} />
                    )}
                  </div>
                ))}
              </div>
            )}

            {/* Projects */}
            <div style={{ marginBottom: '16px' }}>
              <div
                onClick={() => setShowNewProject(true)}
                style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '4px 12px', marginBottom: '4px', cursor: 'pointer' }}
              >
                <span style={{ fontSize: '11px', fontWeight: 600, color: themeColors.text, textTransform: 'uppercase', letterSpacing: '0.5px' }}>Projects</span>
                <button style={{ background: 'none', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', padding: 0 }}><PlusIcon /></button>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
                {projects.map(p => (
                  <button key={p.id} style={{
                    display: 'flex', alignItems: 'center', width: '100%',
                    padding: '8px 12px', background: 'transparent', border: 'none',
                    color: themeColors.text, fontSize: '14px', cursor: 'pointer', textAlign: 'left', borderRadius: '6px'
                  }}><span style={{ color: themeColors.textSecondary, marginRight: '8px', display: 'flex' }}><FolderIcon /></span> {p.name}</button>
                ))}
              </div>
            </div>

            {/* Recent Chats */}
            <div style={{ marginBottom: '16px' }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '4px 12px', marginBottom: '4px' }}>
                <span style={{ fontSize: '11px', fontWeight: 600, color: themeColors.text, textTransform: 'uppercase', letterSpacing: '0.5px' }}>Recent</span>
                <button
                  onClick={() => { setActiveChatId(null); setActiveView('chat'); }}
                  style={{ background: 'transparent', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', display: 'flex', alignItems: 'center', justifyContent: 'center', padding: '4px', borderRadius: '4px' }}
                  title="New Chat"
                >
                  <EditIcon />
                </button>
              </div>

              {recentChats.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '2px' }}>
                  {recentChats.map(c => (
                    <div key={c.id} style={{ position: 'relative' }} onMouseEnter={() => setHoveredChatId(c.id)} onMouseLeave={() => setHoveredChatId(null)}>
                      <button onClick={() => { setActiveChatId(c.id); setActiveView('chat'); }} style={{
                        display: 'flex', alignItems: 'center', width: '100%',
                        padding: '8px 12px', background: activeChatId === c.id || menuOpenChatId === c.id ? (isDark ? '#2A2A2A' : '#EBEBEB') : 'transparent', border: 'none',
                        color: themeColors.text, fontSize: '14px', cursor: 'pointer', textAlign: 'left', borderRadius: '6px',
                        whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis'
                      }}>
                        {editingChatId === c.id ? (
                          <input
                            autoFocus
                            value={editingChatName}
                            onChange={e => setEditingChatName(e.target.value)}
                            onBlur={() => handleRenameSubmit(c)}
                            onKeyDown={e => {
                              if (e.key === 'Enter') handleRenameSubmit(c);
                              if (e.key === 'Escape') setEditingChatId(null);
                            }}
                            style={{
                              flex: 1, background: 'transparent', border: 'none', outline: 'none',
                              color: '#60A5FA', fontSize: '14px', width: '100%', padding: 0
                            }}
                          />
                        ) : (
                          <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis' }}>{c.name}</span>
                        )}
                      </button>
                      {(hoveredChatId === c.id || menuOpenChatId === c.id) && (
                        <div style={{ position: 'absolute', right: '4px', top: '50%', transform: 'translateY(-50%)', display: 'flex', gap: '4px', background: activeChatId === c.id || menuOpenChatId === c.id ? (isDark ? '#2A2A2A' : '#EBEBEB') : themeColors.sidebar, padding: '2px 0 2px 8px', borderRadius: '6px' }}>
                          <button onClick={(e) => togglePin(c, e)} style={{ background: 'transparent', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', padding: '4px', borderRadius: '4px', display: 'flex' }} onMouseEnter={e => e.currentTarget.style.color = themeColors.text} onMouseLeave={e => e.currentTarget.style.color = themeColors.textSecondary}><PinIcon /></button>
                          <button onClick={(e) => { e.stopPropagation(); const rect = e.currentTarget.getBoundingClientRect(); const isNearBottom = window.innerHeight - rect.bottom < 150; setMenuCoords({ top: isNearBottom ? rect.top - 130 : rect.bottom + 4, left: rect.left }); setMenuOpenChatId(c.id); }} style={{ background: 'transparent', border: 'none', color: themeColors.textSecondary, cursor: 'pointer', padding: '4px', borderRadius: '4px', display: 'flex' }} onMouseEnter={e => e.currentTarget.style.color = themeColors.text} onMouseLeave={e => e.currentTarget.style.color = themeColors.textSecondary}><MoreHorizontalIcon /></button>
                        </div>
                      )}
                      {menuOpenChatId === c.id && menuCoords && (
                        <ChatOptionsDropdown chat={c} isDark={isDark} onClose={() => setMenuOpenChatId(null)} onPin={(c) => togglePin(c, { stopPropagation: () => { } } as any)} onRename={renameChat} onDelete={deleteChat} style={{ top: menuCoords.top, left: menuCoords.left }} />
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>

          <div style={{ flex: 1 }} />

          {/* Bottom Profile Button */}
          <button
            onClick={() => setShowUserMenu(true)}
            style={{
              display: 'flex', alignItems: 'center', gap: '12px', width: '100%',
              padding: '8px', background: 'transparent', border: 'none', borderRadius: '8px', cursor: 'pointer', textAlign: 'left',
              transition: 'background 0.2s',
            }}
            onMouseEnter={e => e.currentTarget.style.background = isDark ? '#222' : '#F4F4F4'}
            onMouseLeave={e => e.currentTarget.style.background = 'transparent'}
          >
            <div style={{
              width: '32px', height: '32px', borderRadius: '6px', flexShrink: 0,
              background: isDark ? '#2A2A2A' : '#EBEBEB', display: 'flex', alignItems: 'center', justifyContent: 'center',
              fontSize: '11px', fontWeight: 600, color: themeColors.text, textTransform: 'uppercase'
            }}>{userName ? userName.slice(0, 2) : 'SS'}</div>
            <div style={{ flex: 1, overflow: 'hidden' }}>
              <div style={{ fontSize: '14px', fontWeight: 500, color: themeColors.text, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{userName ? `${userName}` : `Users`}</div>
              <div style={{ fontSize: '13px', color: themeColors.textSecondary }}>Free</div>
            </div>
            <div style={{ color: themeColors.textSecondary, flexShrink: 0 }}><ChevronsUpDownIcon /></div>
          </button>
        </div>
      </aside>

      {/* Popovers rendering */}
      {showUserMenu && (
        <UserMenu
          onClose={() => setShowUserMenu(false)}
          isDark={isDark}
          theme={theme}
          setTheme={setTheme}
          isSidebarPinned={isSidebarPinned}
          setActiveView={setActiveView}
          userName={userName}
          setUserName={handleSetUserName}
          openSecurity={() => setIsSecurityModalOpen(true)}
          openPrivacy={() => setIsPrivacyModalOpen(true)}
          openHelp={() => setIsHelpModalOpen(true)}
        />
      )}
      {showSearch && (
        <SearchPalette
          onClose={() => setShowSearch(false)}
          isDark={isDark}
          actions={[
            { id: 'new-chat', label: 'New chat', icon: <PlusCircleIcon />, group: 'Chats', onSelect: () => createNewChat() },
            ...chatSessions.map(c => ({
              id: c.id, label: c.name, icon: <ListIcon />, group: 'Chats', onSelect: () => { setActiveChatId(c.id); setActiveView('chat'); }
            })),
            { id: 'new-project', label: 'New project', icon: <FolderPlusIcon />, group: 'Projects', onSelect: () => setShowNewProject(true) },
            ...projects.map(p => ({
              id: p.id, label: p.name, icon: <FolderIcon />, group: 'Projects', onSelect: () => { }
            }))
          ]}
        />
      )}
      {showNewProject && (
        <NewProjectModal
          onClose={() => setShowNewProject(false)}
          onCreate={(name) => setProjects(prev => [...prev, { id: 'p' + Date.now(), name }])}
          isDark={isDark}
        />
      )}

      {/* ════ MAIN AREA ════════════════════════════════════════════════════════ */}
      <main style={{ flex: 1, display: 'flex', flexDirection: 'column', position: 'relative', overflow: 'hidden' }}>


        {/* Help Icon Bottom Right */}
        <div style={{
          position: 'absolute', bottom: '20px', right: '20px',
          color: themeColors.textSecondary,
          cursor: 'pointer',
          zIndex: 40,
        }}>
          <HelpIcon />
        </div>

        {/* ─── CHAT OR PLACEHOLDER ─────────────────────────────────────── */}
        {activeView === 'chat' && (
          <>
            {/* ─── WELCOME STATE ─────────────────────────────────────── */}
            {!hasMessages && (
              systemStats?.modelStatus === 'NoModel' ? (
                <div style={{
                  flex: 1, display: 'flex', flexDirection: 'column',
                  justifyContent: 'center', alignItems: 'center',
                  padding: '0 20px 15vh 20px',
                }}>
                  <div className={isSidebarPinned ? 'chat-shift-pinned' : 'chat-shift-collapsed'} style={{
                    width: '100%', maxWidth: '600px', display: 'flex', flexDirection: 'column',
                    alignItems: 'center', textAlign: 'center', transition: 'transform 0.3s ease',
                    background: isDark ? '#1E1E1E' : '#FFFFFF',
                    border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`,
                    padding: '48px 32px',
                    borderRadius: '24px',
                    boxShadow: isDark ? '0 10px 40px rgba(0,0,0,0.3)' : '0 10px 40px rgba(0,0,0,0.05)'
                  }}>
                    <div style={{ marginBottom: '24px', color: '#FF6B35', display: 'flex', justifyContent: 'center' }}>
                      <CubeIcon size={64} />
                    </div>
                    <h1 style={{
                      fontSize: '28px', fontWeight: 600,
                      color: themeColors.text, margin: '0 0 16px 0',
                      letterSpacing: '-0.02em',
                    }}>
                      Welcome to RIGEL — MK-I
                    </h1>
                    <p style={{
                      fontSize: '15px', color: themeColors.textSecondary,
                      lineHeight: '1.6', margin: '0 0 32px 0', maxWidth: '480px'
                    }}>
                      You are running in Lite mode! To start chatting, you need to download a local Artificial Intelligence model.
                    </p>

                    <button
                      onClick={() => setActiveView('models')}
                      style={{
                        background: 'linear-gradient(135deg, #FF6B35 0%, #FF8C5A 100%)',
                        border: 'none',
                        color: '#FFF',
                        fontSize: '14px',
                        fontWeight: 600,
                        padding: '12px 32px',
                        borderRadius: '12px',
                        cursor: 'pointer',
                        boxShadow: '0 4px 12px rgba(255, 107, 53, 0.3)',
                        transition: 'transform 0.2s ease, box-shadow 0.2s ease',
                      }}
                      onMouseEnter={(e) => {
                        e.currentTarget.style.transform = 'translateY(-2px)';
                        e.currentTarget.style.boxShadow = '0 6px 16px rgba(255, 107, 53, 0.4)';
                      }}
                      onMouseLeave={(e) => {
                        e.currentTarget.style.transform = 'translateY(0)';
                        e.currentTarget.style.boxShadow = '0 4px 12px rgba(255, 107, 53, 0.3)';
                      }}
                    >
                      Download a Model
                    </button>
                  </div>
                </div>
              ) : (
                <div style={{
                  flex: 1, display: 'flex', flexDirection: 'column',
                  justifyContent: 'center', alignItems: 'center',
                  padding: '0 20px 15vh 20px',
                }}>
                  <div className={isSidebarPinned ? 'chat-shift-pinned' : 'chat-shift-collapsed'} style={{
                    width: '100%', maxWidth: '850px', display: 'flex', flexDirection: 'column',
                    transition: 'transform 0.3s ease'
                  }}>
                    <div style={{ marginBottom: '16px' }}>
                      <ProjectLogo size={56} isError={hasError} />
                    </div>
                    <h1 style={{
                      fontSize: '32px', fontWeight: 500,
                      color: themeColors.text, margin: '0 0 32px 0',
                      letterSpacing: '-0.02em', textAlign: 'left',
                    }}>
                      Welcome, {userName ? userName.split(' ')[0] : 'User'}
                    </h1>

                    {/* Specialized Input Bar */}
                    <div style={{
                      width: '100%',
                      display: 'flex',
                      flexDirection: 'column',
                      background: isDark ? '#1E1E1E' : '#FFFFFF',
                      border: '1px solid ' + (isDark ? '#333333' : '#EAEAEA'),
                      borderRadius: '16px',
                      padding: '12px 16px',
                      minHeight: '90px',
                      boxShadow: isDark ? '0 4px 12px rgba(0,0,0,0.2)' : '0 4px 12px rgba(0,0,0,0.02)',
                      transition: 'border-color 0.2s ease, box-shadow 0.2s ease',
                    }}>
                      {/* Attachment Area */}
                      {attachment && (
                        <AttachmentInputCard
                          file={attachment}
                          status={attachmentStatus}
                          error={attachmentError}
                          isDark={isDark}
                          onRemove={clearAttachment}
                        />
                      )}

                      {/* Text Input Area */}
                      <input
                        placeholder={isListening ? "Listening..." : "Type / for quick access"}
                        type="text"
                        value={input}
                        onChange={e => setInput(e.target.value)}
                        onKeyDown={handleKeyDown}
                        disabled={isTyping}
                        style={{
                          width: '100%',
                          background: 'transparent',
                          border: 'none',
                          outline: 'none',
                          fontSize: '15px',
                          color: themeColors.text,
                          fontFamily: 'inherit',
                          marginBottom: '12px',
                        }}
                      />

                      {/* Bottom Row Controls */}
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        {/* Left Controls */}
                        <button
                          onClick={handleAttachment}
                          disabled={systemStats?.modelStatus !== 'Active'}
                          title={visionSupported ? 'Attach image or document (max 5MB)' : 'Attach PDF or document only — switch to a vision model for images'}
                          style={{
                            background: isDark ? '#2A2A2A' : '#F5F5F5',
                            border: '1px solid ' + (isDark ? '#333333' : '#E5E5E5'),
                            borderRadius: '8px',
                            width: '32px', height: '32px',
                            padding: 0,
                            color: isDark ? '#A0A0A0' : '#666666',
                            display: 'flex', alignItems: 'center', justifyContent: 'center',
                            cursor: systemStats?.modelStatus !== 'Active' ? 'not-allowed' : 'pointer', flexShrink: 0,
                            opacity: systemStats?.modelStatus !== 'Active' ? 0.5 : 1
                          }}
                        >
                          <PlusIcon />
                        </button>

                        {/* Right Controls */}
                        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                          <div style={{ position: 'relative' }}>
                            <button
                              disabled={currentModelName === 'Loading...' || !!loadingModel}
                              onClick={() => setShowModelDropdown(!showModelDropdown)}
                              style={{
                                display: 'flex', alignItems: 'center', gap: '6px',
                                background: 'none', border: 'none',
                                color: themeColors.textSecondary,
                                fontSize: '13px', fontWeight: 500,
                                cursor: (currentModelName === 'Loading...' || !!loadingModel) ? 'not-allowed' : 'pointer',
                                opacity: (currentModelName === 'Loading...' || !!loadingModel) ? 0.7 : 1,
                              }}
                            >
                              {(currentModelName === 'Loading...' || !!loadingModel) ? (
                                <>
                                  <SpinnerIcon size={14} color={themeColors.textSecondary} />
                                  <span>Switching…</span>
                                </>
                              ) : (
                                <>
                                  <span>{currentModelName}</span>
                                  <ChevronDownIcon />
                                </>
                              )}
                            </button>

                            {showModelDropdown && (
                              <>
                                {/* Backdrop overlay for outside-click close */}
                                <div
                                  onClick={() => setShowModelDropdown(false)}
                                  style={{ position: 'fixed', inset: 0, zIndex: 99 }}
                                />
                                <div style={{
                                  position: 'absolute', bottom: '100%', right: 0, marginBottom: '8px',
                                  background: isDark ? '#2A2A2A' : '#FFFFFF',
                                  border: `1px solid ${themeColors.border}`,
                                  borderRadius: '8px',
                                  padding: '8px',
                                  minWidth: '200px',
                                  boxShadow: '0 4px 12px rgba(0,0,0,0.15)',
                                  zIndex: 100,
                                  animation: 'scaleIn 0.12s ease-out',
                                }}>
                                  {availableModels.length === 0 ? (
                                    <div style={{ padding: '8px', color: themeColors.textSecondary, fontSize: '13px' }}>No models found</div>
                                  ) : (
                                    availableModels.map(model => {
                                      const insufficient = isModelMemoryInsufficient(model, systemStats?.totalMemory);
                                      const isLoadingThis = loadingModel === model;
                                      const isDisabled = insufficient || !!loadingModel;
                                      return (
                                        <button key={model} disabled={isDisabled} onClick={async () => {
                                          setLoadingModel(model);
                                          setShowModelDropdown(false);
                                          await switchModel(model);
                                          setLoadingModel(null);
                                        }} style={{
                                          width: '100%', textAlign: 'left', padding: '8px',
                                          background: currentModelName === model ? (isDark ? '#333' : '#F5F5F5') : 'transparent',
                                          border: 'none',
                                          color: insufficient ? themeColors.textSecondary : themeColors.text, fontSize: '13px',
                                          cursor: isDisabled ? 'not-allowed' : 'pointer', borderRadius: '4px',
                                          display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px',
                                          opacity: insufficient ? 0.6 : 1,
                                        }} onMouseOver={e => { if (currentModelName !== model && !isDisabled) e.currentTarget.style.background = isDark ? '#333' : '#F5F5F5'; }}
                                          onMouseOut={e => { if (currentModelName !== model && !isDisabled) e.currentTarget.style.background = 'transparent'; }}
                                          title={insufficient ? 'Insufficient RAM to load this model' : ''}>
                                          <span style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>{model}</span>
                                          {isLoadingThis ? (
                                            <span style={{ color: '#FF6B35', fontSize: '11px', fontWeight: 600, flexShrink: 0, display: 'flex', alignItems: 'center', gap: '4px' }}>
                                              <SpinnerIcon size={10} color="#FF6B35" /> Loading
                                            </span>
                                          ) : currentModelName === model ? (
                                            <span style={{ color: '#22C55E', fontSize: '11px', fontWeight: 600, flexShrink: 0 }}>Active</span>
                                          ) : insufficient && (
                                            <span style={{ color: '#EF4444', fontSize: '11px', fontWeight: 500, flexShrink: 0 }}>Low RAM</span>
                                          )}
                                        </button>
                                      );
                                    })
                                  )}
                                </div>
                              </>
                            )}
                          </div>

                          <div style={{ display: 'flex', gap: '8px' }}>
                            {/* Mic button - always visible */}
                            <button
                              onClick={handleMicClick}
                              disabled={isTyping}
                              aria-label={isListening ? "Stop recording" : "Voice input"}
                              style={{
                                width: '32px', height: '32px',
                                borderRadius: '6px',
                                background: isListening
                                  ? '#FF4444'
                                  : canSend
                                    ? (isDark ? '#2A2A2A' : '#F5F5F5')
                                    : (isDark ? '#FFFFFF' : '#121212'),
                                border: 'none',
                                display: 'flex', alignItems: 'center', justifyContent: 'center',
                                color: isListening
                                  ? '#FFFFFF'
                                  : canSend
                                    ? themeColors.text
                                    : (isDark ? '#121212' : '#FFFFFF'),
                                cursor: isTyping ? 'not-allowed' : 'pointer',
                                transition: 'all 0.2s ease',
                                opacity: isTyping ? 0.5 : 1,
                                padding: 0,
                              }}
                            >
                              {isListening ? <StopIcon /> : <MicIcon />}
                            </button>


                            {/* Stop or Send button */}
                            {isTyping ? (
                              <button
                                onClick={handleStop}
                                aria-label="Stop"
                                type="button"
                                style={{
                                  width: '32px', height: '32px',
                                  borderRadius: '6px',
                                  background: isDark ? '#FFFFFF' : '#121212',
                                  border: 'none',
                                  display: 'flex', alignItems: 'center', justifyContent: 'center',
                                  color: isDark ? '#121212' : '#FFFFFF',
                                  cursor: 'pointer',
                                  transition: 'all 0.2s ease',
                                  padding: 0,
                                }}
                              >
                                <StopIcon />
                              </button>
                            ) : canSend ? (
                              <button
                                onClick={handleSend}
                                disabled={input.length > 800}
                                aria-label="Send"
                                type="button"
                                style={{
                                  width: '32px', height: '32px',
                                  borderRadius: '6px',
                                  background: isDark ? '#FFFFFF' : '#121212',
                                  border: 'none',
                                  display: 'flex', alignItems: 'center', justifyContent: 'center',
                                  color: isDark ? '#121212' : '#FFFFFF',
                                  cursor: input.length > 800 ? 'not-allowed' : 'pointer',
                                  transition: 'all 0.2s ease',
                                  opacity: input.length > 800 ? 0.5 : 1,
                                  padding: 0,
                                }}
                              >
                                <SendIcon />
                              </button>
                            ) : null}
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              )
            )}

            {/* ─── CHAT STATE ─────────────────────────────────────────── */}
            {hasMessages && (
              <>
                <div style={{
                  flex: 1, overflowY: 'auto',
                  padding: '40px 20px 140px',
                  display: 'flex', flexDirection: 'column',
                  alignItems: 'center',
                }}>
                  <div className={isSidebarPinned ? 'chat-shift' : ''} style={{
                    width: '100%', maxWidth: '850px', display: 'flex', flexDirection: 'column', gap: '32px',
                    transition: 'transform 0.3s ease'
                  }}>
                    {messages.map((rawMsg, index) => {
                      const msg = rawMsg.role === 'user' && !rawMsg.attachments &&
                        (rawMsg.content.includes('[DOCUMENT CONTEXT:') || rawMsg.content.includes('[IMAGE CONTEXT'))
                        ? normalizeMessageFromDb({ id: rawMsg.id, role: rawMsg.role, content: rawMsg.content })
                        : rawMsg;
                      return (
                        <motion.div
                          key={msg.id}
                          initial={{ opacity: 0, y: 20 }}
                          animate={{ opacity: 1, y: 0 }}
                          transition={{ duration: 0.3, ease: 'easeOut', delay: index * 0.05 }}
                          style={{
                            display: 'flex', alignItems: 'flex-start', gap: '16px',
                            flexDirection: msg.role === 'user' ? 'row-reverse' : 'row',
                            alignSelf: msg.role === 'user' ? 'flex-end' : 'stretch',
                            maxWidth: msg.role === 'user' ? '80%' : '100%',
                            width: msg.role === 'user' ? undefined : '100%',
                            minWidth: 0,
                          }}
                        >
                          {/* Avatar */}
                          {msg.role === 'assistant' && (
                            <div style={{
                              width: '32px', height: '32px', borderRadius: '4px', flexShrink: 0,
                              display: 'flex', alignItems: 'center', justifyContent: 'center',
                              background: 'transparent',
                            }}>
                              <ProjectLogo size={24} isError={hasError && msg === messages[messages.length - 1]} />
                            </div>
                          )}

                          {/* Bubble */}
                          <div style={{
                            padding: msg.role === 'user' ? '12px 20px' : '6px 0 0 0',
                            background: msg.role === 'user' ? (isDark ? '#2A2A2A' : '#F4F4F4') : 'transparent',
                            borderRadius: msg.role === 'user' ? '24px' : '0',
                            fontSize: '15px', lineHeight: '1.6',
                            color: themeColors.text,
                            whiteSpace: msg.role === 'user' ? 'pre-wrap' : 'normal', wordBreak: 'break-word',
                            width: '100%', minWidth: 0, overflow: 'hidden',
                          }}>
                            {msg.role === 'assistant' ? (
                              <div className="markdown-body" style={{ color: themeColors.text, maxWidth: '100%', overflow: 'hidden' }}>
                                <ReactMarkdown
                                  remarkPlugins={[remarkGfm]}
                                  components={{
                                    code: CodeBlock,
                                    p: ({ node, ...props }) => <p style={{ margin: '0 0 16px 0', lineHeight: 1.6 }} {...props} />,
                                    a: ({ node, ...props }) => <a style={{ color: '#FF6B35', textDecoration: 'none' }} {...props} />,
                                    ul: ({ node, ...props }) => <ul style={{ margin: '0 0 16px 0', paddingLeft: '24px' }} {...props} />,
                                    ol: ({ node, ...props }) => <ol style={{ margin: '0 0 16px 0', paddingLeft: '24px' }} {...props} />,
                                    li: ({ node, ...props }) => <li style={{ marginBottom: '8px' }} {...props} />,
                                    h1: ({ node, ...props }) => <h1 style={{ fontSize: '24px', fontWeight: 600, margin: '24px 0 16px 0', borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, paddingBottom: '8px' }} {...props} />,
                                    h2: ({ node, ...props }) => <h2 style={{ fontSize: '20px', fontWeight: 600, margin: '24px 0 16px 0' }} {...props} />,
                                    h3: ({ node, ...props }) => <h3 style={{ fontSize: '18px', fontWeight: 600, margin: '20px 0 12px 0' }} {...props} />,
                                    blockquote: ({ node, ...props }) => (
                                      <blockquote style={{
                                        margin: '16px 0', padding: '12px 20px',
                                        borderLeft: '4px solid #FF6B35',
                                        background: isDark ? 'rgba(255, 107, 53, 0.1)' : 'rgba(255, 107, 53, 0.05)',
                                        color: isDark ? '#EAEAEA' : '#333333',
                                        borderRadius: '0 8px 8px 0',
                                        fontStyle: 'italic'
                                      }} {...props} />
                                    ),
                                    table: ({ node, ...props }) => (
                                      <div style={{ overflowX: 'auto', margin: '16px 0' }}>
                                        <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: '14px' }} {...props} />
                                      </div>
                                    ),
                                    th: ({ node, ...props }) => <th style={{ padding: '10px 16px', borderBottom: `2px solid ${isDark ? '#444' : '#CCC'}`, textAlign: 'left', fontWeight: 600, background: isDark ? '#2A2A2A' : '#F4F4F4' }} {...props} />,
                                    td: ({ node, ...props }) => <td style={{ padding: '10px 16px', borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }} {...props} />,
                                    hr: ({ node, ...props }) => <hr style={{ border: 'none', borderTop: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, margin: '24px 0' }} {...props} />,
                                  }}
                                >
                                  {msg.content}
                                </ReactMarkdown>
                              </div>
                            ) : (
                              <UserMessageBubble msg={msg} isDark={isDark} textColor={themeColors.text} />
                            )}
                          </div>
                        </motion.div>
                      );
                    })}
                    <AnimatePresence mode="wait">
                      {isThinking && (
                        <ThinkingIndicator key="thinking" isDark={isDark} />
                      )}
                    </AnimatePresence>
                    <div ref={messagesEndRef} />
                  </div>
                </div>

                {/* Fixed bottom input bar */}
                <div style={{
                  position: 'absolute', bottom: 0, left: 0, right: 0,
                  padding: '0 20px 32px',
                  background: `linear-gradient(to top, ${themeColors.background} 60%, transparent)`,
                  display: 'flex', justifyContent: 'center',
                  pointerEvents: 'none',
                }}>
                  <div className={isSidebarPinned ? 'chat-shift' : ''} style={{
                    width: '100%', maxWidth: '850px', pointerEvents: 'auto',
                    transition: 'transform 0.3s ease'
                  }}>
                    <div style={{
                      width: '100%',
                      display: 'flex',
                      flexDirection: 'column',
                      background: isDark ? '#1E1E1E' : '#FFFFFF',
                      border: '1px solid ' + (isDark ? '#333333' : '#EAEAEA'),
                      borderRadius: '16px',
                      padding: '12px 16px',
                      minHeight: '90px',
                      boxShadow: isDark ? '0 4px 12px rgba(0,0,0,0.2)' : '0 4px 12px rgba(0,0,0,0.02)',
                      transition: 'border-color 0.2s ease, box-shadow 0.2s ease',
                    }}>
                      {/* Attachment Area */}
                      {attachment && (
                        <AttachmentInputCard
                          file={attachment}
                          status={attachmentStatus}
                          error={attachmentError}
                          isDark={isDark}
                          onRemove={clearAttachment}
                        />
                      )}

                      {/* Text Input Area */}
                      <input
                        placeholder={systemStats?.modelStatus === 'NoModel' ? "No AI models installed. Please download a model to chat." : (isListening ? "Listening..." : "Type / for quick access")}
                        type="text"
                        value={input}
                        onChange={e => setInput(e.target.value)}
                        onKeyDown={handleKeyDown}
                        disabled={isTyping || systemStats?.modelStatus === 'NoModel'}
                        style={{
                          width: '100%',
                          background: 'transparent',
                          border: 'none',
                          outline: 'none',
                          fontSize: '15px',
                          color: themeColors.text,
                          fontFamily: 'inherit',
                          marginBottom: '12px',
                        }}
                      />

                      {/* Bottom Row Controls */}
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        {/* Left Controls */}
                        <button
                          onClick={handleAttachment}
                          disabled={systemStats?.modelStatus !== 'Active'}
                          title={visionSupported ? 'Attach image or document (max 5MB)' : 'Attach PDF or document only — switch to a vision model for images'}
                          style={{
                            background: isDark ? '#2A2A2A' : '#F5F5F5',
                            border: '1px solid ' + (isDark ? '#333333' : '#E5E5E5'),
                            borderRadius: '8px',
                            width: '32px', height: '32px',
                            padding: 0,
                            color: isDark ? '#A0A0A0' : '#666666',
                            display: 'flex', alignItems: 'center', justifyContent: 'center',
                            cursor: systemStats?.modelStatus !== 'Active' ? 'not-allowed' : 'pointer', flexShrink: 0,
                            opacity: systemStats?.modelStatus !== 'Active' ? 0.5 : 1
                          }}
                        >
                          <PlusIcon />
                        </button>

                        {/* Right Controls */}
                        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                          <div style={{ position: 'relative' }}>
                            <button
                              disabled={currentModelName === 'Loading...' || !!loadingModel}
                              onClick={() => setShowModelDropdown(!showModelDropdown)}
                              style={{
                                display: 'flex', alignItems: 'center', gap: '4px',
                                background: 'none', border: 'none',
                                color: themeColors.textSecondary,
                                fontSize: '13px', fontWeight: 500,
                                cursor: (currentModelName === 'Loading...' || !!loadingModel) ? 'not-allowed' : 'pointer',
                                opacity: (currentModelName === 'Loading...' || !!loadingModel) ? 0.7 : 1,
                              }}
                            >
                              {(currentModelName === 'Loading...' || !!loadingModel) ? (
                                <span>Loading...</span>
                              ) : (
                                <>
                                  <span>{currentModelName}</span>
                                  <ChevronDownIcon />
                                </>
                              )}
                            </button>

                            {showModelDropdown && (
                              <div style={{
                                position: 'absolute', bottom: '100%', right: 0, marginBottom: '8px',
                                background: isDark ? '#2A2A2A' : '#FFFFFF',
                                border: `1px solid ${themeColors.border}`,
                                borderRadius: '8px',
                                padding: '8px',
                                minWidth: '200px',
                                boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                                zIndex: 100
                              }}>
                                {availableModels.length === 0 ? (
                                  <div style={{ padding: '8px', color: themeColors.textSecondary, fontSize: '13px' }}>No models found</div>
                                ) : (
                                  availableModels.map(model => {
                                    const insufficient = isModelMemoryInsufficient(model, systemStats?.totalMemory);
                                    const isLoadingThis = loadingModel === model;
                                    const isDisabled = insufficient || !!loadingModel;
                                    return (
                                      <button key={model} disabled={isDisabled} onClick={async () => {
                                        setLoadingModel(model);
                                        await switchModel(model);
                                        setLoadingModel(null);
                                        setShowModelDropdown(false);
                                      }} style={{
                                        width: '100%', textAlign: 'left', padding: '8px',
                                        background: currentModelName === model ? (isDark ? '#333' : '#F5F5F5') : 'transparent',
                                        border: 'none',
                                        color: insufficient ? themeColors.textSecondary : themeColors.text, fontSize: '13px',
                                        cursor: isDisabled ? 'not-allowed' : 'pointer', borderRadius: '4px',
                                        display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px',
                                        opacity: insufficient ? 0.6 : 1,
                                      }} onMouseOver={e => { if (currentModelName !== model && !isDisabled) e.currentTarget.style.background = isDark ? '#333' : '#F5F5F5'; }}
                                        onMouseOut={e => { if (currentModelName !== model && !isDisabled) e.currentTarget.style.background = 'transparent'; }}
                                        title={insufficient ? 'Insufficient RAM to load this model' : ''}>
                                        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>{model}</span>
                                        {isLoadingThis ? (
                                          <span style={{ color: '#FF6B35', fontSize: '11px', fontWeight: 600, flexShrink: 0 }}>Loading...</span>
                                        ) : currentModelName === model ? (
                                          <span style={{ color: '#22C55E', fontSize: '11px', fontWeight: 600, flexShrink: 0 }}>Active</span>
                                        ) : insufficient && (
                                          <span style={{ color: '#EF4444', fontSize: '11px', fontWeight: 500, flexShrink: 0 }}>Low RAM</span>
                                        )}
                                      </button>
                                    );
                                  })
                                )}
                              </div>
                            )}
                          </div>

                          <div style={{ display: 'flex', gap: '8px' }}>
                            {/* Mic button - always visible */}
                            <button
                              onClick={handleMicClick}
                              disabled={isTyping}
                              aria-label={isListening ? "Stop recording" : "Voice input"}
                              style={{
                                width: '32px', height: '32px',
                                borderRadius: '6px',
                                background: isListening
                                  ? '#FF4444'
                                  : canSend
                                    ? (isDark ? '#2A2A2A' : '#F5F5F5')
                                    : (isDark ? '#FFFFFF' : '#121212'),
                                border: 'none',
                                display: 'flex', alignItems: 'center', justifyContent: 'center',
                                color: isListening
                                  ? '#FFFFFF'
                                  : canSend
                                    ? themeColors.text
                                    : (isDark ? '#121212' : '#FFFFFF'),
                                cursor: isTyping ? 'not-allowed' : 'pointer',
                                transition: 'all 0.2s ease',
                                opacity: isTyping ? 0.5 : 1,
                                padding: 0,
                              }}
                            >
                              {isListening ? <StopIcon /> : <MicIcon />}
                            </button>


                            {/* Stop or Send button */}
                            {isTyping ? (
                              <button
                                onClick={handleStop}
                                aria-label="Stop"
                                type="button"
                                style={{
                                  width: '32px', height: '32px',
                                  borderRadius: '6px',
                                  background: isDark ? '#FFFFFF' : '#121212',
                                  border: 'none',
                                  display: 'flex', alignItems: 'center', justifyContent: 'center',
                                  color: isDark ? '#121212' : '#FFFFFF',
                                  cursor: 'pointer',
                                  transition: 'all 0.2s ease',
                                  padding: 0,
                                }}
                              >
                                <StopIcon />
                              </button>
                            ) : canSend ? (
                              <button
                                onClick={handleSend}
                                disabled={input.length > 800}
                                aria-label="Send"
                                type="button"
                                style={{
                                  width: '32px', height: '32px',
                                  borderRadius: '6px',
                                  background: isDark ? '#FFFFFF' : '#121212',
                                  border: 'none',
                                  display: 'flex', alignItems: 'center', justifyContent: 'center',
                                  color: isDark ? '#121212' : '#FFFFFF',
                                  cursor: input.length > 800 ? 'not-allowed' : 'pointer',
                                  transition: 'all 0.2s ease',
                                  opacity: input.length > 800 ? 0.5 : 1,
                                  padding: 0,
                                }}
                              >
                                <SendIcon />
                              </button>
                            ) : null}
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>

              </>
            )}
          </>
        )}

        {activeView !== 'chat' && (
          <div style={{ flex: 1, display: 'flex', flexDirection: 'column', overflowY: 'auto' }}>
            {/* Header */}
            <div style={{ padding: '40px 60px', borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: '20px' }}>
                <div>
                  <h1 style={{ fontSize: '28px', fontWeight: 600, color: themeColors.text, margin: '0 0 4px 0', textTransform: 'capitalize' }}>{activeView}</h1>
                  <p style={{ fontSize: '15px', color: themeColors.textSecondary, margin: 0 }}>
                    {activeView === 'documents' && "Manage and organize your knowledge base."}
                    {activeView === 'models' && "Browse installed models and download new ones."}
                  </p>
                </div>
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                {activeView === 'documents' && (
                  <button onClick={handleDocumentsUpload} style={{
                    padding: '8px 16px', background: '#FF6B35', color: '#FFF', border: 'none', borderRadius: '8px',
                    fontSize: '14px', fontWeight: 500, cursor: 'pointer', display: 'flex', alignItems: 'center', gap: '6px'
                  }}>
                    <PlusCircleIcon /> Upload
                  </button>
                )}
                {activeView === 'help' && (
                  <button onClick={() => setIsClearDataModalOpen(true)} style={{
                    padding: '8px 16px', background: '#FF1133', color: '#FFF', border: 'none', borderRadius: '8px',
                    fontSize: '14px', fontWeight: 500, cursor: 'pointer', display: 'flex', alignItems: 'center', gap: '6px'
                  }}>
                    Clear Data
                  </button>
                )}
              </div>
            </div>

            {/* Body */}
            <div style={{ padding: '40px 60px', flex: 1, display: 'flex', flexDirection: 'column', gap: '24px' }}>
              {activeView === 'models' ? (
                <ModelsPanel
                  isDark={isDark}
                  textColor={themeColors.text}
                  mutedColor={themeColors.textSecondary}
                  borderColor={themeColors.border}
                  activeModel={systemStats?.activeModel || ''}
                  installedModels={availableModels}
                  onModelsChanged={refreshModels}
                  totalMemory={systemStats?.totalMemory || 0}
                />
              ) : activeView === 'tools' ? (
                <div style={{ display: 'flex', flexDirection: 'column', height: '100%', width: '100%' }}>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>

                    <div style={{ padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <div>
                        <h3 style={{ margin: '0 0 4px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>Active Model</h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '20px', fontWeight: 600 }}>{systemStats?.activeModel || '-'}</p>
                      </div>
                    </div>

                    <div style={{ height: '1px', background: isDark ? '#333' : '#EAEAEA' }} />

                    <div style={{ display: 'flex', gap: '16px' }}>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h3 style={{ margin: '0 0 12px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>CPU</h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '20px', fontWeight: 600 }}>{systemStats?.cpuUsage || '-'}</p>
                        {systemStats && systemStats.cpuUsageNum !== undefined && (
                          <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
                            <div style={{ height: '4px', borderRadius: '2px', background: isDark ? '#333' : '#EAEAEA', overflow: 'hidden' }}>
                              <div style={{
                                height: '100%',
                                width: `${Math.min(100, systemStats.cpuUsageNum)}%`,
                                background: '#FF6B35',
                              }} />
                            </div>
                            <div style={{ display: 'flex', justifyContent: 'space-between', color: themeColors.textSecondary, fontSize: '11px' }}>
                              <span>Load: {systemStats.cpuUsage}</span>
                              <span>Idle: {(100 - systemStats.cpuUsageNum).toFixed(1)}%</span>
                            </div>
                          </div>
                        )}
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h3 style={{ margin: '0 0 12px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>RAM</h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '20px', fontWeight: 600 }}>{systemStats?.ramUsage || '-'}</p>
                        {systemStats && systemStats.ramUsageBytes !== undefined && (
                          <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
                            <div style={{ height: '4px', borderRadius: '2px', background: isDark ? '#333' : '#EAEAEA', overflow: 'hidden' }}>
                              <div style={{
                                height: '100%',
                                width: `${Math.min(100, (systemStats.ramUsageBytes / systemStats.totalMemory) * 100)}%`,
                                background: '#FF6B35',
                              }} />
                            </div>
                            <div style={{ display: 'flex', justifyContent: 'space-between', color: themeColors.textSecondary, fontSize: '11px' }}>
                              <span>Used: {systemStats.ramUsage}</span>
                              <span>Free: {((systemStats.totalMemory - systemStats.ramUsageBytes) / (1024 * 1024 * 1024)).toFixed(1)} GB</span>
                            </div>
                          </div>
                        )}
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h3 style={{ margin: '0 0 12px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>GPU</h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '18px', fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }} title={systemStats?.gpuType || '-'}>
                          {systemStats?.gpuType || '-'}
                        </p>
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h3 style={{ margin: '0 0 12px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>Temperature</h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '20px', fontWeight: 600 }}>{systemStats?.temperature && systemStats.temperature !== 'N/A' ? systemStats.temperature : 'Not Supported'}</p>
                        {systemStats && systemStats.temperatureNum !== undefined && systemStats.temperatureNum !== null ? (
                          <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
                            <div style={{ height: '4px', borderRadius: '2px', background: isDark ? '#333' : '#EAEAEA', overflow: 'hidden' }}>
                              <div style={{
                                height: '100%',
                                width: `${Math.min(100, systemStats.temperatureNum)}%`,
                                background: systemStats.temperatureNum >= 85 ? '#EF4444' : systemStats.temperatureNum >= 65 ? '#FF6B35' : '#22C55E',
                              }} />
                            </div>
                            <div style={{ display: 'flex', justifyContent: 'space-between', color: themeColors.textSecondary, fontSize: '11px' }}>
                              <span>Temp: {systemStats.temperature}</span>
                              <span style={{ color: systemStats.temperatureNum >= 85 ? '#EF4444' : themeColors.textSecondary }}>Limit: 100°C</span>
                            </div>
                          </div>
                        ) : (
                          <p style={{ margin: '6px 0 0 0', color: themeColors.textSecondary, fontSize: '10px', lineHeight: '1.3', fontStyle: 'italic' }}>
                            Temp reporting is unavailable in virtual machines or nested sandbox environments.
                          </p>
                        )}
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h3 style={{ margin: '0 0 12px 0', color: themeColors.textSecondary, fontSize: '13px', textTransform: 'uppercase', letterSpacing: '0.5px' }}>
                          {systemStats?.isUsbDrive ? 'External Drive' : 'Storage'}
                        </h3>
                        <p style={{ margin: 0, color: themeColors.text, fontSize: '20px', fontWeight: 600 }}>
                          {systemStats && systemStats.storageTotal > 0
                            ? `${(systemStats.storageUsed / (1024 * 1024 * 1024)).toFixed(1)} GB`
                            : '-'}
                        </p>
                        {systemStats && systemStats.storageTotal > 0 && (
                          <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
                            <div style={{ height: '4px', borderRadius: '2px', background: isDark ? '#333' : '#EAEAEA', overflow: 'hidden' }}>
                              <div style={{
                                height: '100%',
                                width: `${Math.min(100, (systemStats.storageUsed / systemStats.storageTotal) * 100)}%`,
                                background: '#FF6B35',
                              }} />
                            </div>
                            <div style={{ display: 'flex', justifyContent: 'space-between', color: themeColors.textSecondary, fontSize: '11px' }}>
                              <span>Used: {(systemStats.storageUsed / (1024 * 1024 * 1024)).toFixed(1)} GB</span>
                              <span>Free: {(systemStats.storageAvailable / (1024 * 1024 * 1024)).toFixed(1)} GB</span>
                            </div>
                          </div>
                        )}
                      </div>
                    </div>

                    <div style={{ height: '1px', background: isDark ? '#333' : '#EAEAEA' }} />

                    <div style={{ display: 'flex', gap: '16px' }}>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <span style={{ color: themeColors.textSecondary, fontSize: '14px' }}>Documents</span>
                        <span style={{ color: themeColors.text, fontSize: '18px', fontWeight: 600 }}>{systemStats?.documents ?? '-'}</span>
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <span style={{ color: themeColors.textSecondary, fontSize: '14px' }}>Embeddings</span>
                        <span style={{ color: themeColors.text, fontSize: '18px', fontWeight: 600 }}>{systemStats?.embeddings ?? '-'}</span>
                      </div>
                      <div style={{ flex: 1, padding: '16px 20px', borderRadius: '12px', background: isDark ? '#1E1E1E' : '#FFF', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <span style={{ color: themeColors.textSecondary, fontSize: '14px' }}>Memory Items</span>
                        <span style={{ color: themeColors.text, fontSize: '18px', fontWeight: 600 }}>{systemStats?.memoryItems ?? '-'}</span>
                      </div>
                    </div>
                  </div>
                </div>
              ) : activeView === 'security' ? (
                <div style={{ display: 'flex', flexDirection: 'column', width: '100%', gap: '24px' }}>
                  {/* Summary Card */}
                  <div style={{ padding: '24px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                    <p style={{ fontSize: '15px', color: themeColors.textSecondary, lineHeight: '1.6', margin: 0 }}>
                      RIGEL — MK-I is built from the ground up for maximum physical security and host separation.
                      By designing a sandboxed runtime running entirely off a USB drive or local disk, your corporate secrets, code scripts,
                      and personal memory remain physically under your ownership at all times.
                    </p>
                  </div>

                  {/* Details Grid */}
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: '20px' }}>
                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <p style={{ fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.5', margin: 0 }}>
                        RIGEL — MK-I runs zero background daemons or services on the host OS. All temporary variables, libraries, and weights reside on your portable drive, meaning unplugging the USB leaves zero traces on the parent host.
                      </p>
                    </div>

                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <h3 style={{ fontSize: '15px', fontWeight: 600, color: '#FF6B35', margin: '0 0 8px 0' }}>2. Full Network Isolation</h3>
                      <p style={{ fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.5', margin: 0 }}>
                        The local server API bounds strictly to the loopback address (<code style={{ fontFamily: 'monospace', color: themeColors.text }}>127.0.0.1</code>). It rejects external host bindings, making it fully unreachable from other devices on the local network or the wider internet.
                      </p>
                    </div>

                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <h3 style={{ fontSize: '15px', fontWeight: 600, color: '#FF6B35', margin: '0 0 8px 0' }}>3. Secure Local Key Storage</h3>
                      <p style={{ fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.5', margin: 0 }}>
                        When connecting optional external APIs or integrations, all credentials are cryptographically secured locally using OS-native secure enclave APIs or locally-salted encryption variables, preventing raw access.
                      </p>
                    </div>

                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <h3 style={{ fontSize: '15px', fontWeight: 600, color: '#FF6B35', margin: '0 0 8px 0' }}>4. Sandboxed Embedding Datastores</h3>
                      <p style={{ fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.5', margin: 0 }}>
                        The Vector DB (SQLite) and local conversation models run directly through native C/Rust bindings inside the application context. No third-party network database dependencies are present or permitted.
                      </p>
                    </div>
                  </div>
                </div>
              ) : activeView === 'privacy' ? (
                <div style={{ display: 'flex', flexDirection: 'column', width: '100%', gap: '24px' }}>
                  {/* Summary Card */}
                  <div style={{ padding: '24px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                    <p style={{ fontSize: '15px', color: themeColors.textSecondary, lineHeight: '1.6', margin: 0 }}>
                      We believe privacy should be absolute, not optional. RIGEL — MK-I is engineered with a Zero-Cloud philosophy:
                      no user accounts, no analytics databases, no crash tracking services, and absolutely no telemetry.
                    </p>
                  </div>

                  {/* Core Policies */}
                  <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
                    {[
                      {
                        title: 'Zero Remote Data Leakage',
                        description: 'Your prompt requests, uploaded context documents, voice recognition audio streams, and synthesized memories are processed on your local CPU/GPU cores. No packet containing prompts or logs ever leaves your local loopback runtime.'
                      },
                      {
                        title: 'Opt-Out Telemetry & No Cookies',
                        description: 'There are no trackers, marketing cookies, or tracking headers embedded anywhere in our code. We collect exactly 0 bytes of usage statistics or model preference histories.'
                      },
                      {
                        title: 'Physical Deletion Architecture',
                        description: 'Unlike cloud databases where "deleted" messages remain stored on remote backup tapes, clicking "Clear Data" in RIGEL — MK-I runs strict SQLite database wipes (`DELETE` transactions) and permanently unlinks source files from your drive storage.'
                      },
                      {
                        title: 'Offline-First Executable',
                        description: 'Apart from initially downloading model files from HuggingFace/Model repositories (which you can also sideload by placing them manually into the `models/` directory), the application requires absolutely no active Internet connection to operate.'
                      }
                    ].map((policy, i) => (
                      <div key={i} style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                        <h4 style={{ fontSize: '15px', fontWeight: 600, color: themeColors.text, margin: '0 0 6px 0' }}>{policy.title}</h4>
                        <p style={{ fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.5', margin: 0 }}>{policy.description}</p>
                      </div>
                    ))}
                  </div>
                </div>
              ) : activeView === 'help' ? (
                <div style={{ display: 'flex', flexDirection: 'column', width: '100%', gap: '24px' }}>
                  {/* First Run Section */}
                  <div style={{ padding: '24px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                    <h2 style={{ fontSize: '18px', fontWeight: 600, color: themeColors.text, margin: '0 0 16px 0' }}>Quick Start Guide</h2>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                      <div style={{ display: 'flex', gap: '12px', fontSize: '14px', lineHeight: '1.5' }}>
                        <span style={{ fontWeight: 600, color: '#FF6B35' }}>1. Plug USB</span>
                        <span style={{ color: themeColors.textSecondary }}>Insert your RIGEL — MK-I drive. On Windows, double-click <code style={{ fontFamily: 'monospace' }}>RIGEL.bat</code>. On Mac, double-click <code style={{ fontFamily: 'monospace' }}>RIGEL.command</code>.</span>
                      </div>
                      <div style={{ display: 'flex', gap: '12px', fontSize: '14px', lineHeight: '1.5' }}>
                        <span style={{ fontWeight: 600, color: '#FF6B35' }}>2. Open App</span>
                        <span style={{ color: themeColors.textSecondary }}>The interface will open automatically in your browser at <a href="http://127.0.0.1:8080" target="_blank" rel="noreferrer" style={{ color: '#FF6B35', textDecoration: 'none' }}>http://127.0.0.1:8080</a>.</span>
                      </div>
                      <div style={{ display: 'flex', gap: '12px', fontSize: '14px', lineHeight: '1.5' }}>
                        <span style={{ fontWeight: 600, color: '#FF6B35' }}>3. Download</span>
                        <span style={{ color: themeColors.textSecondary }}>Head over to the <strong>Models</strong> tab and download a model (Qwen2.5 1.5B is highly recommended for best memory recall).</span>
                      </div>
                    </div>
                  </div>

                  {/* Specs & Hardware */}
                  <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: '20px' }}>
                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <h3 style={{ fontSize: '15px', fontWeight: 600, color: themeColors.text, margin: '0 0 12px 0' }}>Hardware Requirements</h3>
                      <ul style={{ paddingLeft: '20px', fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.6', margin: 0 }}>
                        <li><strong>System RAM:</strong> 8 GB minimum (16 GB highly recommended for multitasking)</li>
                        <li><strong>Disk Space:</strong> USB 3.0 stick with at least 2 GB free (App + tiny model)</li>
                        <li><strong>OS Compatibility:</strong> 64-bit Windows 10+ or macOS 12+</li>
                      </ul>
                    </div>

                    <div style={{ padding: '20px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                      <h3 style={{ fontSize: '15px', fontWeight: 600, color: themeColors.text, margin: '0 0 12px 0' }}>USB Storage Map</h3>
                      <ul style={{ paddingLeft: '20px', fontSize: '14px', color: themeColors.textSecondary, lineHeight: '1.6', margin: 0 }}>
                        <li><code style={{ fontFamily: 'monospace' }}>models/</code>: Stores downloaded GGUF files</li>
                        <li><code style={{ fontFamily: 'monospace' }}>data/</code>: SQLite files containing conversations & preferences</li>
                        <li><code style={{ fontFamily: 'monospace' }}>uploads/</code>: Attached PDFs and text documents</li>
                        <li><code style={{ fontFamily: 'monospace' }}>logs/</code>: Troubleshooting application execution files</li>
                      </ul>
                    </div>
                  </div>

                  {/* Best Models Table */}
                  <div style={{ padding: '24px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                    <h3 style={{ fontSize: '15px', fontWeight: 600, color: themeColors.text, margin: '0 0 16px 0' }}>Model Recommendations</h3>
                    <div style={{ overflowX: 'auto' }}>
                      <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: '14px', textAlign: 'left' }}>
                        <thead>
                          <tr style={{ borderBottom: `2px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                            <th style={{ padding: '8px 12px', color: themeColors.textSecondary }}>Model Tier</th>
                            <th style={{ padding: '8px 12px', color: themeColors.textSecondary }}>File Size</th>
                            <th style={{ padding: '8px 12px', color: themeColors.textSecondary }}>Primary Use Case / Recommendation</th>
                          </tr>
                        </thead>
                        <tbody>
                          <tr style={{ borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                            <td style={{ padding: '12px', fontWeight: 500 }}>SmolLM2 360M</td>
                            <td style={{ padding: '12px' }}>~300 MB</td>
                            <td style={{ padding: '12px', color: themeColors.textSecondary }}>Prove USB speed works. Fast smoke testing. Limited memory.</td>
                          </tr>
                          <tr style={{ borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                            <td style={{ padding: '12px', fontWeight: 500 }}>Qwen3 0.6B</td>
                            <td style={{ padding: '12px' }}>~400 MB</td>
                            <td style={{ padding: '12px', color: themeColors.textSecondary }}>Best sub-1B model. Balanced reasoning, multilingual chat.</td>
                          </tr>
                          <tr style={{ borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                            <td style={{ padding: '12px', fontWeight: 500 }}>Qwen2.5 1.5B</td>
                            <td style={{ padding: '12px' }}>~1.0 GB</td>
                            <td style={{ padding: '12px', color: '#FF6B35', fontWeight: 500 }}>BEST FOR MEMORY. Excellent cross-session recall and reasoning.</td>
                          </tr>
                          <tr style={{ borderBottom: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                            <td style={{ padding: '12px', fontWeight: 500 }}>Llama 3.2 1B</td>
                            <td style={{ padding: '12px' }}>~770 MB</td>
                            <td style={{ padding: '12px', color: themeColors.textSecondary }}>Meta model. 128k context budget. Ideal for parsing documents.</td>
                          </tr>
                          <tr>
                            <td style={{ padding: '12px', fontWeight: 500 }}>Phi-3.5 Mini</td>
                            <td style={{ padding: '12px' }}>~2.2 GB</td>
                            <td style={{ padding: '12px', color: themeColors.textSecondary }}>Microsoft. Advanced coding/logic. Needs 16 GB RAM for comfort.</td>
                          </tr>
                        </tbody>
                      </table>
                    </div>
                  </div>

                  {/* Troubleshooting FAQ */}
                  <div style={{ padding: '24px', background: isDark ? '#1E1E1E' : '#FFF', borderRadius: '12px', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}` }}>
                    <h3 style={{ fontSize: '15px', fontWeight: 600, color: themeColors.text, margin: '0 0 16px 0' }}>Troubleshooting</h3>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
                      <div>
                        <h4 style={{ fontSize: '14px', fontWeight: 600, color: themeColors.text, margin: '0 0 4px 0' }}>Why does it say "No active model"?</h4>
                        <p style={{ fontSize: '14px', color: themeColors.textSecondary, margin: 0 }}>You need to download a model from the Models tab first, or manually copy a GGUF file into the <code style={{ fontFamily: 'monospace' }}>models/</code> directory on the USB stick.</p>
                      </div>
                      <div>
                        <h4 style={{ fontSize: '14px', fontWeight: 600, color: themeColors.text, margin: '0 0 4px 0' }}>Why are response generation times slow?</h4>
                        <p style={{ fontSize: '14px', color: themeColors.textSecondary, margin: 0 }}>The first message takes ~30 seconds as the GGUF weights are loaded into RAM. Subsequential answers should generate quickly. If it stays slow, verify your RAM usage in the Tools panel.</p>
                      </div>
                      <div>
                        <h4 style={{ fontSize: '14px', fontWeight: 600, color: themeColors.text, margin: '0 0 4px 0' }}>Why isn't cross-session memory working correctly?</h4>
                        <p style={{ fontSize: '14px', color: themeColors.textSecondary, margin: 0 }}>Verify that you are using a recommended model of at least 1.5B parameters (like Qwen2.5 1.5B). Very tiny models (e.g. 360M) often fail to follow the strict formatting template required by the memory engine.</p>
                      </div>
                    </div>
                  </div>
                </div>
              ) : activeView === 'documents' ? (
                <div style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
                  {documents.length === 0 ? (
                    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flex: 1, color: themeColors.textSecondary, fontSize: '15px' }}>
                      No document is there till now
                    </div>
                  ) : (
                    <div style={{ flex: 1 }}>
                      <h3 style={{ fontSize: '14px', fontWeight: 600, color: themeColors.textSecondary, margin: '0 0 16px 0', textTransform: 'uppercase', letterSpacing: '0.5px' }}>Uploaded Files</h3>
                      <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                        {documents.map((doc, i) => (
                          <React.Fragment key={doc.id}>
                            {i > 0 && <div style={{ height: '1px', background: isDark ? '#333' : '#EAEAEA' }} />}
                            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '14px 0' }}>
                              <div style={{ display: 'flex', alignItems: 'center', gap: '16px', minWidth: 0, flex: 1 }}>
                                <div style={{
                                  width: '44px', height: '44px', borderRadius: '10px', flexShrink: 0,
                                  background: isDark ? '#2A2A2A' : '#FFF5F0',
                                  border: `1px solid ${isDark ? '#333' : '#FFE0D0'}`,
                                  display: 'flex', alignItems: 'center', justifyContent: 'center', color: '#FF6B35',
                                }}>
                                  <DocumentIcon />
                                </div>
                                <div style={{ minWidth: 0 }}>
                                  <div style={{
                                    fontSize: '15px', fontWeight: 500, color: themeColors.text,
                                    marginBottom: '4px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
                                  }}>
                                    {doc.name || 'Untitled'}
                                  </div>
                                  <div style={{ display: 'flex', alignItems: 'center', gap: '10px', fontSize: '13px', color: themeColors.textSecondary }}>
                                    <span style={{
                                      padding: '2px 8px', borderRadius: '4px', fontSize: '11px', fontWeight: 600,
                                      background: isDark ? '#333' : '#F0F0F0',
                                      color: themeColors.textSecondary,
                                    }}>
                                      {fileTypeLabel(doc.file_type, doc.name)}
                                    </span>
                                    <span>{doc.size}</span>
                                    {doc.status === 'Processing' && (
                                      <span style={{ color: '#F59E0B', display: 'flex', alignItems: 'center', gap: '4px' }}>
                                        <SpinnerIcon size={12} color="#F59E0B" /> Processing
                                      </span>
                                    )}
                                  </div>
                                </div>
                              </div>
                              <div style={{ display: 'flex', alignItems: 'center', gap: '16px', flexShrink: 0 }}>
                                <span style={{ fontSize: '13px', color: themeColors.textSecondary, whiteSpace: 'nowrap' }}>
                                  {formatRelativeDate(doc.date)}
                                </span>
                                <button
                                  onClick={() => setDocumentToDelete(doc)}
                                  title="Delete file"
                                  style={{
                                    display: 'flex', alignItems: 'center', justifyContent: 'center',
                                    width: '36px', height: '36px', borderRadius: '8px',
                                    background: isDark ? '#2A2A2A' : '#F5F5F5',
                                    color: '#EF4444', border: `1px solid ${isDark ? '#333' : '#EAEAEA'}`,
                                    cursor: 'pointer', transition: 'background 0.15s',
                                  }}
                                  onMouseEnter={e => { e.currentTarget.style.background = isDark ? '#3A2020' : '#FEE2E2'; }}
                                  onMouseLeave={e => { e.currentTarget.style.background = isDark ? '#2A2A2A' : '#F5F5F5'; }}
                                >
                                  <TrashIcon />
                                </button>
                              </div>
                            </div>
                          </React.Fragment>
                        ))}
                        <div style={{ height: '1px', background: isDark ? '#333' : '#EAEAEA' }} />
                      </div>
                    </div>
                  )}
                </div>
              ) : (
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flex: 1, color: themeColors.textSecondary, fontSize: '15px' }}>
                  Your {activeView} data is currently empty.
                </div>
              )}
            </div>
          </div>
        )}
        {chatToDelete && (
          <div style={{ position: 'fixed', inset: 0, zIndex: 9999, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
            <div style={{ position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.5)' }} onClick={() => setChatToDelete(null)} />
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
              <h2 style={{ margin: '0 0 16px 0', fontSize: '18px', fontWeight: 600, color: themeColors.text }}>Delete chat?</h2>
              <p style={{ margin: '0 0 12px 0', fontSize: '15px', color: themeColors.text }}>
                This will delete <strong style={{ color: themeColors.text }}>{chatToDelete.name}</strong>.
              </p>
              <p style={{ margin: '0 0 24px 0', fontSize: '14px', color: themeColors.textSecondary }}>
                This chat and its saved memory will be permanently deleted.
              </p>
              <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '12px' }}>
                <button onClick={() => setChatToDelete(null)} style={{
                  padding: '10px 20px', borderRadius: '24px', border: `1px solid ${themeColors.border}`,
                  background: 'transparent', color: themeColors.text, fontSize: '14px', fontWeight: 500, cursor: 'pointer'
                }}>Cancel</button>
                <button onClick={confirmDelete} style={{
                  padding: '10px 20px', borderRadius: '24px', border: 'none',
                  background: '#FF1133', color: '#FFF', fontSize: '14px', fontWeight: 500, cursor: 'pointer'
                }}>Delete</button>
              </div>
            </div>
          </div>
        )}
      </main>

      {/* Delete Document Modal */}
      {documentToDelete && (
        <div style={{ position: 'fixed', inset: 0, zIndex: 9999, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div style={{ position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.5)' }} onClick={() => setDocumentToDelete(null)} />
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
            <h2 style={{ margin: '0 0 16px 0', fontSize: '18px', fontWeight: 600, color: themeColors.text }}>Delete Document</h2>
            <p style={{ margin: '0 0 16px 0', fontSize: '14px', color: themeColors.textSecondary }}>
              Are you sure you want to delete <strong style={{ color: themeColors.text }}>{documentToDelete.name}</strong>? This action cannot be undone.
            </p>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '12px' }}>
              <button onClick={() => setDocumentToDelete(null)} style={{
                padding: '10px 20px', borderRadius: '24px', border: `1px solid ${themeColors.border}`,
                background: 'transparent', color: themeColors.text, fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Cancel</button>
              <button onClick={confirmDeleteDocument} style={{
                padding: '10px 20px', borderRadius: '24px', border: 'none',
                background: '#FF1133', color: '#FFF', fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Delete</button>
            </div>
          </div>
        </div>
      )}

      {/* Error Modal */}
      {errorMessage && (
        <div style={{ position: 'fixed', inset: 0, zIndex: 9999, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div style={{ position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.5)' }} onClick={() => setErrorMessage(null)} />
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
            <h2 style={{ margin: '0 0 16px 0', fontSize: '18px', fontWeight: 600, color: themeColors.text }}>Notice</h2>
            <p style={{ margin: '0 0 24px 0', fontSize: '14px', color: themeColors.textSecondary, lineHeight: 1.5 }}>
              {errorMessage}
            </p>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '12px' }}>
              <button onClick={() => setErrorMessage(null)} style={{
                padding: '10px 20px', borderRadius: '24px', border: 'none',
                background: '#FF1133', color: '#FFF', fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Dismiss</button>
            </div>
          </div>
        </div>
      )}

      <SecurityModal isOpen={isSecurityModalOpen} onClose={() => setIsSecurityModalOpen(false)} />
      <PrivacyModal isOpen={isPrivacyModalOpen} onClose={() => setIsPrivacyModalOpen(false)} />
      <HelpCenterModal isOpen={isHelpModalOpen} onClose={() => setIsHelpModalOpen(false)} />

      {isClearDataModalOpen && (
        <div style={{ position: 'fixed', inset: 0, zIndex: 9999, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div style={{ position: 'absolute', inset: 0, background: 'rgba(0,0,0,0.5)' }} onClick={() => setIsClearDataModalOpen(false)} />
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
            <h2 style={{ margin: '0 0 16px 0', fontSize: '18px', fontWeight: 600, color: themeColors.text }}>Clear Data</h2>
            <p style={{ margin: '0 0 16px 0', fontSize: '14px', color: themeColors.textSecondary }}>
              Select the data you want to permanently delete. This action cannot be undone.
            </p>

            <div style={{ display: 'flex', flexDirection: 'column', gap: '12px', marginBottom: '24px' }}>
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', color: themeColors.text, fontSize: '15px' }}>
                <input type="checkbox" checked={clearChats && clearDocs && clearMemory} onChange={(e) => {
                  const val = e.target.checked;
                  setClearChats(val); setClearDocs(val); setClearMemory(val);
                }} style={{ width: '16px', height: '16px', cursor: 'pointer' }} />
                Select All
              </label>
              <div style={{ height: '1px', background: isDark ? '#333' : '#EAEAEA' }} />
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', color: themeColors.text, fontSize: '15px' }}>
                <input type="checkbox" checked={clearDocs} onChange={(e) => setClearDocs(e.target.checked)} style={{ width: '16px', height: '16px', cursor: 'pointer' }} />
                Documents (Vector DB)
              </label>
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', color: themeColors.text, fontSize: '15px' }}>
                <input type="checkbox" checked={clearChats} onChange={(e) => setClearChats(e.target.checked)} style={{ width: '16px', height: '16px', cursor: 'pointer' }} />
                Delete Chats Completely
              </label>
              <label style={{ display: 'flex', alignItems: 'center', gap: '8px', cursor: 'pointer', color: themeColors.text, fontSize: '15px' }}>
                <input type="checkbox" checked={clearMemory} onChange={(e) => setClearMemory(e.target.checked)} style={{ width: '16px', height: '16px', cursor: 'pointer' }} />
                Erase Entire Memory
              </label>
            </div>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '12px' }}>
              <button onClick={() => setIsClearDataModalOpen(false)} style={{
                padding: '10px 20px', borderRadius: '24px', border: `1px solid ${themeColors.border}`,
                background: 'transparent', color: themeColors.text, fontSize: '14px', fontWeight: 500, cursor: 'pointer'
              }}>Cancel</button>
              <button onClick={handleClearData} disabled={!clearChats && !clearDocs && !clearMemory || isClearingData} style={{
                padding: '10px 20px', borderRadius: '24px', border: 'none',
                background: '#FF1133', color: '#FFF', fontSize: '14px', fontWeight: 500, cursor: 'pointer', opacity: (!clearChats && !clearDocs && !clearMemory || isClearingData) ? 0.5 : 1
              }}>
                {isClearingData ? 'Clearing...' : 'Clear Selected'}
              </button>
            </div>
          </div>
        </div>
      )}

      <style>{`
        @keyframes fadeIn {
          from { opacity: 0; }
          to { opacity: 1; }
        }
        @keyframes scaleIn {
          from { transform: scale(0.97) translateY(4px); opacity: 0; }
          to { transform: scale(1) translateY(0); opacity: 1; }
        }
        @keyframes scaleInCenter {
          from { transform: translate(-50%, -50%) scale(0.95) translateY(10px); opacity: 0; }
          to { transform: translate(-50%, -50%) scale(1) translateY(0); opacity: 1; }
        }
        @keyframes scaleInTop {
          from { transform: translateX(-50%) scale(0.95) translateY(10px); opacity: 0; }
          to { transform: translateX(-50%) scale(1) translateY(0); opacity: 1; }
        }
        @keyframes msgDot {
          0%, 80%, 100% { opacity: 0.3; transform: scale(0.8); }
          40% { opacity: 1; transform: scale(1.1); }
        }
        @keyframes spin {
          from { transform: rotate(0deg); }
          to { transform: rotate(360deg); }
        }
        @media (min-width: 1024px) {
          .chat-shift {
            transform: translateX(-40px);
          }
        }
        * { box-sizing: border-box; }
        input::placeholder { color: ${isDark ? '#666666' : '#999999'}; }
        
        /* Custom scrollbar for search palette */
        div::-webkit-scrollbar {
          width: 6px;
        }
        div::-webkit-scrollbar-thumb {
          background-color: ${isDark ? '#333' : '#E5E5E5'};
          border-radius: 3px;
        }
      `}</style>
    </div>
  );
}
