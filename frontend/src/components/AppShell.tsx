import { useMemo, useState } from 'react';
import { useTheme } from '@/context/useTheme';
import { ChatWorkspace } from '@/features/chat/ChatWorkspace';
import { FileExplorer } from '@/features/files/FileExplorer';

// import { ModelManager } from '@/features/models/ModelManager';
import { OverviewPanel } from '@/features/overview/OverviewPanel';
import { PluginsPanel } from '@/features/plugins/PluginsPanel';
import { SettingsPanel } from '@/features/settings/SettingsPanel';
import { TerminalPanel } from '@/features/terminal/TerminalPanel';
import type { WorkspaceSection, WorkspaceSectionKey } from '@/types/workspace';

const sections: WorkspaceSection[] = [
  {
    key: 'overview',
    label: 'Overview',
    description: 'Startup status, architecture, and launch flow.',
    status: 'Ready',
  },
  {
    key: 'chat',
    label: 'Chat',
    description: 'Conversation UI connected to backend-owned inference.',
    status: 'Interactive',
  },
  {
    key: 'settings',
    label: 'Settings',
    description: 'Launcher, runtime, and product configuration controls.',
    status: 'Ready',
  },
  {
    key: 'models',
    label: 'Models',
    description: 'Runtime and model selection surfaces.',
    status: 'Ready',
  },
  {
    key: 'files',
    label: 'Files',
    description: 'Workspace and plugin browsing.',
    status: 'Ready',
  },
  {
    key: 'plugins',
    label: 'Plugins',
    description: 'Plugin inspection and lifecycle management.',
    status: 'Ready',
  },
  {
    key: 'terminal',
    label: 'Terminal',
    description: 'Operational logs and command surfaces.',
    status: 'Ready',
  },
];

function renderSection(section: WorkspaceSectionKey) {
  switch (section) {
    case 'overview':
      return <OverviewPanel />;
    case 'chat':
      return <ChatWorkspace />;

    case 'settings':
      return <SettingsPanel />;
    case 'models':
      return null; // <ModelManager />
    case 'files':
      return <FileExplorer />;
    case 'plugins':
      return <PluginsPanel />;
    case 'terminal':
      return <TerminalPanel />;
    default:
      return <OverviewPanel />;
  }
}

export function AppShell() {
  const { theme, setTheme, resolvedTheme } = useTheme();
  const [activeSection, setActiveSection] = useState<WorkspaceSectionKey>('overview');

  const activeSectionData = sections.find((section) => section.key === activeSection) ?? sections[0];
  const subtitle = useMemo(
    () =>
      theme === 'dark'
        ? 'Premium control surface for RIGEL — MK-I.'
        : 'Bright workspace for operating RIGEL — MK-I.',
    [theme],
  );

  return (
    <div className="app-shell">
      <aside className="sidebar glass-panel">
        <div className="brand-lockup">
          <div className="brand-badge">RG</div>
          <div>
            <p className="eyebrow">RIGEL</p>
            <h1>MK-I</h1>
          </div>
        </div>

        <nav className="nav-stack" aria-label="Primary">
          {sections.map((section) => (
            <button
              key={section.key}
              className={`nav-button ${activeSection === section.key ? 'nav-button--active' : ''}`}
              onClick={() => setActiveSection(section.key)}
              type="button"
            >
              <span className="nav-dot" />
              <span className="nav-copy">
                <strong>{section.label}</strong>
                <small>{section.status}</small>
              </span>
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">
          <button className="theme-toggle" onClick={() => setTheme(theme === 'dark' ? 'light' : theme === 'light' ? 'dark' : 'system')} type="button">
            {resolvedTheme === 'dark' ? 'Switch to light' : 'Switch to dark'}
          </button>
          <div className="operator-card">
            <span className="operator-avatar">SS</span>
            <div>
              <p>Operator</p>
              <strong>MK-I Control Mode</strong>
            </div>
          </div>
        </div>
      </aside>

      <main className="workspace">
        <header className="workspace-header">
          <div>
            <p className="eyebrow">Control Interface</p>
            <h2>{activeSectionData.label}</h2>
            <p className="header-copy">{subtitle}</p>
          </div>
          <div className="status-stack">
            <span className="status-pill">Rust launcher path active</span>
            <span className="model-pill">{activeSectionData.description}</span>
          </div>
        </header>

        <section className="summary-grid">
          <article className="summary-card glass-panel">
            <p className="eyebrow">Launcher</p>
            <h3>Rust Native</h3>
            <p>Verifies config, runtime, health, browser launch, and process monitoring.</p>
          </article>
          <article className="summary-card glass-panel">
            <p className="eyebrow">Backend</p>
            <h3>FastAPI Runtime</h3>
            <p>Owns orchestration, APIs, and local system integration instead of the UI.</p>
          </article>
          <article className="summary-card glass-panel">
            <p className="eyebrow">Frontend</p>
            <h3>Product Modules</h3>
            <p>Chat, settings, models, files, plugins, terminal, and memory are now separate surfaces.</p>
          </article>
        </section>

        <section className="workspace-panel glass-panel">
          <div className="workspace-panel__header">
            <div>
              <p className="eyebrow">Active Section</p>
              <h3>{activeSectionData.label}</h3>
            </div>
            <span className="status-chip">{activeSectionData.status}</span>
          </div>
          <div className="workspace-panel__body">{renderSection(activeSection)}</div>
        </section>
      </main>
    </div>
  );
}
