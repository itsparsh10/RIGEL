const fileEntries = [
  'workspace/projects/rigel-design-notes.md',
  'workspace/prompts/system-bootstrap.txt',
  'workspace/sessions/2026-06-29.json',
  'plugins/example-plugin/manifest.json',
] as const;

export function FileExplorer() {
  return (
    <div className="feature-layout">
      <section className="feature-card">
        <p className="eyebrow">File Explorer</p>
        <h3>Workspace and plugin files</h3>
        <div className="item-list">
          {fileEntries.map((entry) => (
            <article key={entry} className="item-row">
              <div>
                <strong>{entry.split('/').at(-1)}</strong>
                <p>{entry}</p>
              </div>
              <span className="status-chip">Indexed</span>
            </article>
          ))}
        </div>
      </section>

      <section className="feature-card">
        <p className="eyebrow">Rules</p>
        <h3>Backend mediated access</h3>
        <p>
          File browsing should remain permission-aware and backend controlled, with the UI rendering
          directory trees and file metadata instead of touching the filesystem directly.
        </p>
      </section>
    </div>
  );
}
